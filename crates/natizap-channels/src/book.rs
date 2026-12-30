//! The channels the account follows and the posts of the one open, read
//! from `channels.db` at once and fetched again from WhatsApp, which does
//! not push channel posts the way it pushes chat messages.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{AppContext as _, AsyncApp, Context, Entity, Task, WeakEntity};
use natizap_profiles::{save_picture, scan_pictures};
use natizap_protocol::whatsapp_rust::prelude::EventKind;
use natizap_protocol::{ActionError, Channel, ChatId, Protocol, channel_invite};

use crate::files::{self, PostFiles};
use crate::page::{drop_incomplete, merge};
use crate::store::{Post, Store};

/// How many posts one fetch asks for.
const PAGE: u32 = 30;
/// The rest between two channels looked up: asking for all at once looks
/// like abuse to WhatsApp, which may restrict the account.
const LOOKUP_GAP: Duration = Duration::from_millis(400);
/// The rest after WhatsApp says it is asked too often.
const BUSY_REST: Duration = Duration::from_secs(30);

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
    /// The photos and videos of posts.
    files: Entity<PostFiles>,
    /// Where channel pictures are kept on disk.
    pictures_dir: PathBuf,
    /// The saved pictures, by channel.
    pictures: HashMap<ChatId, PathBuf>,
    /// Channels waiting to be looked up for what their list leaves out:
    /// how many follow them, and their picture.
    pending: VecDeque<ChatId>,
    /// Channels looked up in this run.
    looked_up: HashSet<ChatId>,
    /// Looking a channel up, or resting after one.
    looking_up: bool,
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
    /// the store at `path`, their pictures in `pictures_dir` and the photos
    /// and videos of their posts in `posts_dir`.
    pub fn new(
        protocol: Entity<Protocol>,
        path: &Path,
        pictures_dir: PathBuf,
        posts_dir: PathBuf,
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
        prune_files(store.clone(), posts_dir.clone(), cx);
        let files = cx.new(|_| PostFiles::new(protocol.clone(), posts_dir));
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
            files,
            pictures_dir,
            pictures: HashMap::new(),
            pending: VecDeque::new(),
            looked_up: HashSet::new(),
            looking_up: false,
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

    /// The photos and videos of posts.
    pub(crate) fn files(&self) -> &Entity<PostFiles> {
        &self.files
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
        cx.spawn(async move |this, cx| {
            let channels = match listing.await {
                Ok(channels) => channels,
                Err(error) => {
                    tracing::warn!(%error, "could not list the channels followed");
                    return;
                }
            };
            let _ = this.update(cx, |book, cx| book.list(channels, cx));
        })
        .detach();
    }

    /// Takes `channels` as the ones followed, and looks up those not looked
    /// up yet.
    fn list(&mut self, mut channels: Vec<Channel>, cx: &mut Context<Self>) {
        channels.sort_by_key(|channel| channel.name.to_lowercase());
        keep_followers(&mut channels, &self.channels);
        self.channels = channels;
        self.keep_channels(cx);
        self.pending = self
            .channels
            .iter()
            .map(|channel| &channel.id)
            .filter(|id| !self.looked_up.contains(*id))
            .cloned()
            .collect();
        self.look_up_next(cx);
        cx.notify();
    }

    /// Writes the channels followed to the store.
    fn keep_channels(&self, cx: &mut Context<Self>) {
        let (store, channels) = (self.store.clone(), self.channels.clone());
        cx.background_spawn(async move {
            if let Some(mut store) = lock(store.as_ref())
                && let Err(error) = store.follow(&channels)
            {
                tracing::error!(%error, "could not keep the channels followed");
            }
        })
        .detach();
    }

    /// Looks up one channel at a time, with a rest after each.
    fn look_up_next(&mut self, cx: &mut Context<Self>) {
        if self.looking_up {
            return;
        }
        let Some(channel) = self.pending.pop_front() else {
            return;
        };
        self.looking_up = true;
        let asking = self.protocol.read(cx).channel(&channel, cx);
        cx.spawn(async move |this, cx| {
            let answer = asking.await;
            let busy = matches!(answer, Err(ActionError::Busy));
            match answer {
                Ok(found) => {
                    let picture = found.picture.clone();
                    let _ = this.update(cx, |book, cx| book.found(&found, cx));
                    if let Some(picture) = picture {
                        Self::fetch_picture(&this, &channel, &picture, cx).await;
                    }
                }
                // Asked again with the next list.
                Err(error) => tracing::debug!(%error, "could not look a channel up"),
            }
            let rest = if busy { BUSY_REST } else { LOOKUP_GAP };
            cx.background_executor().timer(rest).await;
            let _ = this.update(cx, |book, cx| {
                book.looking_up = false;
                if busy {
                    book.pending.push_back(channel);
                }
                book.look_up_next(cx);
            });
        })
        .detach();
    }

    /// Takes in what a channel's own lookup adds to the list.
    fn found(&mut self, found: &Channel, cx: &mut Context<Self>) {
        self.looked_up.insert(found.id.clone());
        let Some(channel) = self.channels.iter_mut().find(|known| known.id == found.id) else {
            return;
        };
        channel.followers = found.followers;
        self.keep_channels(cx);
        cx.notify();
    }

    /// Downloads `channel`'s picture at `path` and keeps it on disk for the
    /// next start.
    async fn fetch_picture(
        this: &WeakEntity<Self>,
        channel: &ChatId,
        path: &str,
        cx: &mut AsyncApp,
    ) {
        let Ok((fetching, dir)) = this.read_with(cx, |book, cx| {
            let fetching = book.protocol.read(cx).channel_picture(path, cx);
            (fetching, book.pictures_dir.clone())
        }) else {
            return;
        };
        let bytes = match fetching.await {
            Ok(bytes) => bytes,
            Err(error) => {
                tracing::warn!(%error, "could not download a channel's picture");
                return;
            }
        };
        let owner = channel.clone();
        let saved = cx
            .background_spawn(async move { save_picture(&dir, &owner, &bytes) })
            .await;
        match saved {
            Ok(file) => {
                let _ = this.update(cx, |book, cx| {
                    book.pictures.insert(channel.clone(), file);
                    cx.notify();
                });
            }
            Err(error) => tracing::warn!(%error, "could not keep a channel's picture"),
        }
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
            let (count, posts) = match fetched {
                Ok(posts) => {
                    let count = posts.len();
                    let shown = posts.into_iter().filter(|post| !post.copy);
                    (count, Some(shown.map(Post::of).collect::<Vec<_>>()))
                }
                Err(error) => {
                    tracing::warn!(%error, "could not fetch a channel's posts");
                    (0, None)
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
                    if count < PAGE as usize && before.is_some() {
                        book.reached_start = true;
                    }
                    if before.is_none() {
                        drop_incomplete(&mut book.posts, &posts);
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

/// Gives `channels`, listed without their follower counts, the ones already
/// `known`.
fn keep_followers(channels: &mut [Channel], known: &[Channel]) {
    for channel in channels.iter_mut().filter(|channel| channel.followers == 0) {
        if let Some(before) = known.iter().find(|before| before.id == channel.id) {
            channel.followers = before.followers;
        }
    }
}

/// Deletes the files in `dir` of posts no longer in `store`.
fn prune_files(store: Option<Arc<Mutex<Store>>>, dir: PathBuf, cx: &Context<ChannelBook>) {
    cx.background_spawn(async move {
        // Listed before the store is read, so a file that arrives meanwhile
        // is not taken for one left behind.
        let found = files::list(&dir);
        let kept = match lock(store.as_ref()).map(|store| store.kept()) {
            Some(Ok(kept)) => kept,
            Some(Err(error)) => {
                tracing::warn!(%error, "could not read which channel posts are kept");
                return;
            }
            None => return,
        };
        let kept = kept
            .iter()
            .map(|(channel, server_id)| files::stem(channel, *server_id))
            .collect();
        files::prune(&found, &kept);
    })
    .detach();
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

    fn channel(id: &str, followers: u64) -> Channel {
        Channel {
            id: ChatId::new(id),
            name: id.to_owned(),
            description: None,
            followers,
            verified: false,
            invite: None,
            muted: false,
            picture: None,
        }
    }

    #[test]
    fn a_new_list_does_not_forget_who_follows() {
        let mut listed = [channel("a@newsletter", 0), channel("b@newsletter", 0)];
        keep_followers(&mut listed, &[channel("a@newsletter", 1200)]);
        assert_eq!(listed.map(|channel| channel.followers), [1200, 0]);
    }
}
