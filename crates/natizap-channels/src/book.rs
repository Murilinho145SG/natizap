//! The channels the account follows and the posts of the one open, read
//! from `channels.db` at once and fetched again from WhatsApp, which does
//! not push channel posts the way it pushes chat messages.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gpui::{AppContext as _, Context, Entity, Task};
use natizap_profiles::{save_picture, scan_pictures};
use natizap_protocol::whatsapp_rust::prelude::EventKind;
use natizap_protocol::{Channel, ChatId, Protocol, channel_invite};

use crate::store::{Post, Store};

/// How many posts one fetch asks for.
const PAGE: u32 = 30;

/// Why following a channel did not work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FollowError {
    /// The text is not a channel link.
    NotALink,
    /// WhatsApp refused, or no channel is behind the link.
    Refused,
}

/// The channels followed, and the one open with its posts.
pub struct ChannelBook {
    protocol: Entity<Protocol>,
    /// `None` only when not even an in-memory store opens.
    store: Option<Arc<Mutex<Store>>>,
    channels: Vec<Channel>,
    open: Option<ChatId>,
    /// The open channel's posts, newest first.
    posts: Vec<Post>,
    /// Fetching the open channel's posts.
    fetching: bool,
    /// Every earlier post of the open channel is here.
    reached_start: bool,
    /// Where channel pictures are kept on disk.
    pictures_dir: PathBuf,
    /// The saved pictures, by channel.
    pictures: HashMap<ChatId, PathBuf>,
    /// The picture path each saved picture was fetched from, so a changed
    /// picture is fetched again.
    fetched: HashMap<ChatId, String>,
    /// Channels whose pictures are waiting to be downloaded.
    pending: VecDeque<(ChatId, String)>,
    /// The channel whose picture is downloading.
    fetching_picture: Option<ChatId>,
    _tasks: Vec<Task<()>>,
}

impl std::fmt::Debug for ChannelBook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChannelBook")
            .field("channels", &self.channels.len())
            .field("open", &self.open)
            .finish_non_exhaustive()
    }
}

impl ChannelBook {
    /// Follows the account's channels through `protocol`, keeping them in
    /// the store at `path` and their pictures in `pictures_dir`.
    pub fn new(
        protocol: Entity<Protocol>,
        path: &Path,
        pictures_dir: PathBuf,
        cx: &mut Context<Self>,
    ) -> Self {
        let store = Store::open(path).or_else(|error| {
            tracing::error!(%error, "could not open the channels; keeping them in memory");
            Store::in_memory()
        });
        let store = store
            .map_err(|error| tracing::error!(%error, "no channel store at all"))
            .ok()
            .map(|store| Arc::new(Mutex::new(store)));
        let channels = lock(store.as_ref())
            .and_then(|store| store.channels().ok())
            .unwrap_or_default();
        // Each connection may bring channels followed on the phone meanwhile.
        let connected = protocol.read(cx).subscribe(&[EventKind::Connected]);
        let follow = cx.spawn(async move |this, cx| {
            while connected.recv().await.is_ok() {
                if this.update(cx, ChannelBook::refresh).is_err() {
                    break;
                }
            }
        });
        let scan_dir = pictures_dir.clone();
        let scan = cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn(async move { scan_pictures(&scan_dir) })
                .await;
            let _ = this.update(cx, |book, cx| {
                for (channel, path) in found {
                    book.pictures.entry(channel).or_insert(path);
                }
                cx.notify();
            });
        });
        Self {
            protocol,
            store,
            channels,
            open: None,
            posts: Vec::new(),
            fetching: false,
            reached_start: false,
            pictures_dir,
            pictures: HashMap::new(),
            fetched: HashMap::new(),
            pending: VecDeque::new(),
            fetching_picture: None,
            _tasks: vec![follow, scan],
        }
    }

    /// The channels followed, by name.
    #[must_use]
    pub fn channels(&self) -> &[Channel] {
        &self.channels
    }

    /// The channel open, if any.
    #[must_use]
    pub fn open_channel(&self) -> Option<&Channel> {
        let open = self.open.as_ref()?;
        self.channels.iter().find(|channel| channel.id == *open)
    }

    pub(crate) fn posts(&self) -> &[Post] {
        &self.posts
    }

    pub(crate) fn fetching(&self) -> bool {
        self.fetching
    }

    pub(crate) fn reached_start(&self) -> bool {
        self.reached_start
    }

    /// `channel`'s picture saved on disk, if one was fetched.
    pub(crate) fn picture(&self, channel: &ChatId) -> Option<PathBuf> {
        self.pictures.get(channel).cloned()
    }

    /// Asks WhatsApp again which channels the account follows.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let listing = self.protocol.read(cx).channels(cx);
        let store = self.store.clone();
        cx.spawn(async move |this, cx| {
            let channels = match listing.await {
                Ok(channels) => channels,
                Err(error) => {
                    tracing::warn!(%error, "could not list the channels followed");
                    return;
                }
            };
            let kept = channels.clone();
            cx.background_spawn(async move {
                if let Some(mut store) = lock(store.as_ref())
                    && let Err(error) = store.follow(&kept)
                {
                    tracing::error!(%error, "could not keep the channels followed");
                }
            })
            .await;
            let _ = this.update(cx, |book, cx| {
                let mut channels = channels;
                channels.sort_by_key(|channel| channel.name.to_lowercase());
                book.channels = channels;
                book.want_pictures(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Queues the pictures of channels whose picture was not fetched this
    /// run or has changed since it was.
    fn want_pictures(&mut self, cx: &mut Context<Self>) {
        let missing: Vec<(ChatId, String)> = self
            .channels
            .iter()
            .filter_map(|channel| {
                let path = channel.picture.clone()?;
                let fetched = self.fetched.get(&channel.id) == Some(&path);
                let queued = self.pending.iter().any(|(wanted, _)| *wanted == channel.id);
                let downloading = self.fetching_picture.as_ref() == Some(&channel.id);
                (!fetched && !queued && !downloading).then(|| (channel.id.clone(), path))
            })
            .collect();
        self.pending.extend(missing);
        self.fetch_next_picture(cx);
    }

    /// Downloads one channel's picture at a time, keeping it on disk for the
    /// next start.
    fn fetch_next_picture(&mut self, cx: &mut Context<Self>) {
        if self.fetching_picture.is_some() {
            return;
        }
        let Some((channel, path)) = self.pending.pop_front() else {
            return;
        };
        self.fetching_picture = Some(channel.clone());
        let fetching = self.protocol.read(cx).channel_picture(path.clone(), cx);
        let dir = self.pictures_dir.clone();
        cx.spawn(async move |this, cx| {
            let saved = match fetching.await {
                Ok(bytes) => {
                    let chat = channel.clone();
                    cx.background_spawn(async move { save_picture(&dir, &chat, &bytes) })
                        .await
                        .ok()
                }
                Err(error) => {
                    tracing::warn!(
                        %error,
                        channel = channel.as_str(),
                        "could not download a channel's picture"
                    );
                    None
                }
            };
            let _ = this.update(cx, |book, cx| {
                book.fetching_picture = None;
                if let Some(file) = saved {
                    book.pictures.insert(channel.clone(), file);
                    book.fetched.insert(channel, path);
                }
                cx.notify();
                book.fetch_next_picture(cx);
            });
        })
        .detach();
    }

    /// Opens `channel`: its posts kept show at once, then the latest are
    /// fetched.
    pub fn open(&mut self, channel: ChatId, cx: &mut Context<Self>) {
        self.posts = lock(self.store.as_ref())
            .and_then(|store| store.posts(&channel).ok())
            .unwrap_or_default();
        self.open = Some(channel);
        self.reached_start = false;
        cx.notify();
        self.fetch(None, cx);
    }

    /// Fetches the posts before the earliest one shown.
    pub(crate) fn fetch_earlier(&mut self, cx: &mut Context<Self>) {
        if self.fetching || self.reached_start {
            return;
        }
        let before = self.posts.last().map(|post| post.server_id);
        self.fetch(before, cx);
    }

    fn fetch(&mut self, before: Option<u64>, cx: &mut Context<Self>) {
        let Some(channel) = self.open.clone() else {
            return;
        };
        self.fetching = true;
        let fetching = self
            .protocol
            .read(cx)
            .channel_posts(&channel, before, PAGE, cx);
        let store = self.store.clone();
        cx.spawn(async move |this, cx| {
            let fetched = fetching.await;
            let posts: Option<Vec<Post>> = match fetched {
                Ok(posts) => Some(posts.into_iter().map(Post::of).collect()),
                Err(error) => {
                    tracing::warn!(%error, "could not fetch a channel's posts");
                    None
                }
            };
            let keeping = (channel.clone(), posts.clone());
            cx.background_spawn(async move {
                if let (Some(posts), Some(mut store)) = (&keeping.1, lock(store.as_ref()))
                    && let Err(error) = store.keep(&keeping.0, posts)
                {
                    tracing::error!(%error, "could not keep a channel's posts");
                }
            })
            .await;
            let _ = this.update(cx, |book, cx| {
                book.fetching = false;
                if book.open.as_ref() != Some(&channel) {
                    return;
                }
                if let Some(posts) = posts {
                    if posts.len() < PAGE as usize && before.is_some() {
                        book.reached_start = true;
                    }
                    merge(&mut book.posts, posts);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Reacts to the open channel's post `server_id` with `emoji`, counting
    /// it at once.
    pub(crate) fn react(&mut self, server_id: u64, emoji: &str, cx: &mut Context<Self>) {
        let Some(channel) = self.open.clone() else {
            return;
        };
        if let Some(post) = self
            .posts
            .iter_mut()
            .find(|post| post.server_id == server_id)
        {
            match post.reactions.iter_mut().find(|(shown, _)| shown == emoji) {
                Some((_, count)) => *count += 1,
                None => post.reactions.push((emoji.to_owned(), 1)),
            }
            cx.notify();
        }
        let reacting =
            self.protocol
                .read(cx)
                .react_to_post(&channel, server_id, emoji.to_owned(), cx);
        cx.background_spawn(async move {
            if let Err(error) = reacting.await {
                tracing::warn!(%error, "could not react to a channel's post");
            }
        })
        .detach();
    }

    /// Follows the channel `link` leads to, opening it.
    pub(crate) fn follow(
        &mut self,
        link: &str,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), FollowError>> {
        let Some(invite) = channel_invite(link) else {
            return Task::ready(Err(FollowError::NotALink));
        };
        let following = self.protocol.read(cx).follow_channel(invite, cx);
        cx.spawn(async move |this, cx| {
            let channel = following.await.map_err(|error| {
                tracing::warn!(%error, "could not follow a channel");
                FollowError::Refused
            })?;
            let _ = this.update(cx, |book, cx| {
                let id = channel.id.clone();
                if !book.channels.iter().any(|known| known.id == id) {
                    book.channels.push(channel);
                    book.channels
                        .sort_by_key(|channel| channel.name.to_lowercase());
                }
                book.open(id, cx);
                book.refresh(cx);
            });
            Ok(())
        })
    }

    /// Stops following `channel`.
    pub fn unfollow(&mut self, channel: &ChatId, cx: &mut Context<Self>) {
        self.channels.retain(|known| known.id != *channel);
        if self.open.as_ref() == Some(channel) {
            self.open = None;
            self.posts.clear();
        }
        cx.notify();
        let leaving = self.protocol.read(cx).unfollow_channel(channel, cx);
        cx.spawn(async move |this, cx| {
            if let Err(error) = leaving.await {
                tracing::warn!(%error, "could not unfollow a channel");
            }
            let _ = this.update(cx, ChannelBook::refresh);
        })
        .detach();
    }

    /// Mutes `channel`'s updates, or unmutes them.
    pub fn set_muted(&mut self, channel: &ChatId, muted: bool, cx: &mut Context<Self>) {
        if let Some(known) = self.channels.iter_mut().find(|known| known.id == *channel) {
            known.muted = muted;
        }
        cx.notify();
        let muting = self.protocol.read(cx).mute_channel(channel, muted, cx);
        cx.background_spawn(async move {
            if let Err(error) = muting.await {
                tracing::warn!(%error, "could not mute a channel");
            }
        })
        .detach();
    }
}

/// Adds `fetched` to `posts`, newest first, a post fetched again taking the
/// place of the one shown.
fn merge(posts: &mut Vec<Post>, fetched: Vec<Post>) {
    for post in fetched {
        match posts
            .iter_mut()
            .find(|shown| shown.server_id == post.server_id)
        {
            Some(shown) => *shown = post,
            None => posts.push(post),
        }
    }
    posts.sort_by_key(|post| std::cmp::Reverse(post.server_id));
}

/// The store, unless a panic while it was held left it unusable.
fn lock(store: Option<&Arc<Mutex<Store>>>) -> Option<std::sync::MutexGuard<'_, Store>> {
    store?
        .lock()
        .map_err(|_| tracing::error!("the channel store was left unusable"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn post(server_id: u64, text: &str) -> Post {
        Post {
            server_id,
            sent_at: 0,
            kind: None,
            text: Some(text.into()),
            thumbnail: None,
            reactions: Vec::new(),
            edited: false,
        }
    }

    #[test]
    fn posts_fetched_again_replace_those_shown_newest_first() {
        let mut posts = vec![post(5, "old five"), post(3, "three")];
        merge(
            &mut posts,
            vec![post(6, "six"), post(5, "new five"), post(1, "one")],
        );
        let shown: Vec<_> = posts
            .iter()
            .filter_map(|post| post.text.as_deref())
            .collect();
        assert_eq!(shown, ["six", "new five", "three", "one"]);
    }
}
