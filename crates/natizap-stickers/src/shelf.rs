//! The favorite stickers: read from WhatsApp each time the connection comes
//! up, kept on disk in between, with their files downloaded for showing.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{Context, Entity, Task};
use natizap_protocol::whatsapp_rust::prelude::{Event, EventKind};
use natizap_protocol::{Content, Media, Protocol, Sticker};

use crate::store::{StickerStore, StoredPack};

mod files;
mod packs;

use files::{FIRST_PAUSE, Wanted, save};
pub(crate) use files::{Part, file_path_in};
pub use packs::{Pack, PackId};

/// A sticker kept here, and its file once downloaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptSticker {
    /// The sticker.
    pub sticker: Sticker,
    /// Where its file is, once here.
    pub file: Option<PathBuf>,
    /// Where its sound is, once here, when it has one.
    pub sound_file: Option<PathBuf>,
}

impl KeptSticker {
    /// Whether it can be sent: from its file, or by its link while that
    /// still works.
    #[must_use]
    pub fn sendable(&self) -> bool {
        self.file.is_some() || !self.sticker.media.link_expired()
    }
}

/// A change to keep on disk.
enum Write {
    Favorites(Vec<Sticker>),
    Pack(StoredPack),
    PackGone(PackId),
}

/// The account's favorite stickers, as its phone keeps them, and the packs
/// made here, which stay on this computer. Notifies observers when they
/// change.
pub struct StickerShelf {
    protocol: Entity<Protocol>,
    /// Where sticker files are kept.
    dir: PathBuf,
    favorites: Vec<KeptSticker>,
    /// The packs made here, oldest first.
    packs: Vec<Pack>,
    /// What to keep on disk, in order.
    writes: async_channel::Sender<Write>,
    /// The sounds of stickers messages carried, by their sticker's hash,
    /// for those that become favorites on the phone later.
    heard: HashMap<String, Media>,
    /// Files being fetched or waiting to be, by their sticker's hash.
    fetching: HashSet<(String, Part)>,
    /// Files waiting to be downloaded, next first.
    queue: VecDeque<Wanted>,
    /// Whether a download is under way, or the queue rests after one failed.
    busy: bool,
    /// How long to rest after the next failure.
    pause: Duration,
    /// Whether the phone sent a linking sync since the last read.
    linked: bool,
    _tasks: [Task<()>; 4],
}

impl std::fmt::Debug for StickerShelf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StickerShelf")
            .field("favorites", &self.favorites.len())
            .finish_non_exhaustive()
    }
}

impl StickerShelf {
    /// The favorites kept at `store_path`, with their files in `dir`,
    /// brought up to date from WhatsApp whenever the connection comes up.
    pub fn new(
        protocol: &Entity<Protocol>,
        store_path: PathBuf,
        dir: PathBuf,
        cx: &mut Context<Self>,
    ) -> Self {
        let (writes, to_write) = async_channel::unbounded();
        let (loaded_tx, loaded) = async_channel::bounded(1);
        let writing = cx.background_spawn(keep_writing(store_path, to_write, loaded_tx));
        let loading = cx.spawn(async move |this, cx| {
            let Ok((favorites, packs)) = loaded.recv().await else {
                return;
            };
            let _ = this.update(cx, |shelf, cx| {
                shelf.replace(favorites, false, cx);
                shelf.show_packs(packs, cx);
            });
        });
        let connects = protocol.read(cx).subscribe(&[EventKind::Connected]);
        let refreshing = cx.spawn(async move |this, cx| {
            while connects.recv().await.is_ok() {
                if this.update(cx, Self::refresh).is_err() {
                    break;
                }
            }
        });
        let events = protocol.read(cx).subscribe(&[
            EventKind::Messages,
            EventKind::HistorySync,
            EventKind::OfflineSyncCompleted,
        ]);
        let hearing = cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                let reading = Arc::clone(&event);
                let stickers = cx
                    .background_spawn(async move { live_stickers(&reading) })
                    .await;
                let heard = this.update(cx, |shelf, cx| shelf.hear(&event, stickers, cx));
                if heard.is_err() {
                    break;
                }
            }
        });
        Self {
            protocol: protocol.clone(),
            dir,
            favorites: Vec::new(),
            packs: Vec::new(),
            writes,
            heard: HashMap::new(),
            fetching: HashSet::new(),
            queue: VecDeque::new(),
            busy: false,
            pause: FIRST_PAUSE,
            linked: false,
            _tasks: [writing, loading, refreshing, hearing],
        }
    }

    /// The favorites, newest first, as the phone shows them.
    pub fn favorites(&self) -> impl Iterator<Item = &KeptSticker> {
        self.favorites.iter().rev()
    }

    /// The hashes of the favorites, to tell whether a sticker is one.
    #[must_use]
    pub fn hashes(&self) -> HashSet<String> {
        self.favorites
            .iter()
            .map(|favorite| favorite.sticker.hash.clone())
            .collect()
    }

    /// Keeps `sticker` among the favorites, or takes it out, here and on
    /// the account's other devices. `file` is where it already is on disk,
    /// when a message brought it.
    pub fn set_favorite(
        &mut self,
        sticker: Sticker,
        file: Option<PathBuf>,
        favorite: bool,
        cx: &mut Context<Self>,
    ) {
        let mut stickers: Vec<Sticker> = self
            .favorites
            .iter()
            .map(|kept| kept.sticker.clone())
            .filter(|kept| kept.hash != sticker.hash)
            .collect();
        if favorite {
            stickers.push(sticker.clone());
        }
        if let Some(file) = file.filter(|_| favorite) {
            self.copy_in(sticker.hash.clone(), file, cx);
        }
        self.replace(stickers, true, cx);
        self.sync_favorite(sticker, favorite, cx);
    }

    /// Tells the account's other devices whether `sticker` is a favorite.
    fn sync_favorite(&self, sticker: Sticker, favorite: bool, cx: &mut Context<Self>) {
        let hash = sticker.hash.clone();
        let file = Some(self.file_for(&sticker)).filter(|file| file.exists());
        let syncing = self
            .protocol
            .read(cx)
            .set_favorite_sticker(sticker, file, favorite, cx);
        cx.spawn(async move |this, cx| match syncing.await {
            Ok(media) => {
                let _ = this.update(cx, |shelf, _| shelf.lives_at(&hash, &media));
            }
            Err(error) => {
                tracing::warn!(%error, "favorite sticker not synced to the other devices");
            }
        })
        .detach();
    }

    /// Notes where WhatsApp's servers now hold the sticker `hash`.
    fn lives_at(&mut self, hash: &str, media: &Media) {
        let mut moved = false;
        for kept in self.every_mut(hash) {
            if kept.sticker.media != *media {
                kept.sticker.media = media.clone();
                moved = true;
            }
        }
        if moved {
            self.keep();
            self.keep_packs();
        }
    }

    /// The folder sticker files are kept in.
    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// Takes the picture of the sticker `hash` a message brought to `from`,
    /// off the UI thread, rather than downloading it again.
    fn copy_in(&mut self, hash: String, from: PathBuf, cx: &mut Context<Self>) {
        let to = self.file_path(&hash, Part::Picture);
        // Counted as being fetched, so nothing downloads it meanwhile.
        if to.exists() || !self.fetching.insert((hash.clone(), Part::Picture)) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let kept = to.clone();
            let copied = cx
                .background_spawn(async move {
                    let bytes = std::fs::read(&from).map_err(|error| error.to_string())?;
                    save(&kept, &bytes)
                })
                .await;
            let _ = this.update(cx, |shelf, cx| {
                shelf.fetching.remove(&(hash.clone(), Part::Picture));
                match copied {
                    Ok(()) => shelf.found(&hash, Part::Picture, &to, cx),
                    // Downloaded instead.
                    Err(_) => shelf.fetch_missing(cx),
                }
            });
        })
        .detach();
    }

    /// Takes what `event` tells of favorites: the `stickers` in it, and the
    /// end of the sync that follows linking, after which the phone may have
    /// moved favorites to fresh links.
    fn hear(&mut self, event: &Event, stickers: Vec<Sticker>, cx: &mut Context<Self>) {
        match event {
            Event::HistorySync(_) => self.linked = true,
            Event::OfflineSyncCompleted(_) if std::mem::take(&mut self.linked) => {
                self.refresh(cx);
            }
            _ => {}
        }
        if !stickers.is_empty() {
            self.adopt(stickers, cx);
        }
    }

    /// Learns the sounds of `stickers`, kept with the messages that brought
    /// them: WhatsApp's list of favorites says none.
    pub fn learn_sounds(&mut self, stickers: Vec<Sticker>, cx: &mut Context<Self>) {
        self.adopt(stickers.into_iter().filter(is_live).collect(), cx);
    }

    /// Takes the fresh links of `stickers`, just seen in messages, for the
    /// favorites that have no file: a favorite kept for long points at a
    /// file WhatsApp's servers dropped, and sending it again in any chat,
    /// even from the phone, puts it back there. It is also how the sound of
    /// a favorite the phone keeps is learned.
    fn adopt(&mut self, stickers: Vec<Sticker>, cx: &mut Context<Self>) {
        let (mut found, mut heard) = (false, false);
        for sticker in stickers {
            if let Some(sound) = &sticker.sound {
                self.heard.insert(sticker.hash.clone(), sound.clone());
            }
            for kept in self.every_mut(&sticker.hash) {
                if kept.file.is_none() {
                    kept.sticker.media = sticker.media.clone();
                    found = true;
                }
                if kept.sound_file.is_none() && sticker.sound.is_some() {
                    kept.sticker.sound.clone_from(&sticker.sound);
                    heard = true;
                }
            }
        }
        if heard {
            self.keep();
            self.keep_packs();
        }
        if found || heard {
            self.fetch_missing(cx);
            cx.notify();
        }
    }

    /// Reads the favorites from WhatsApp, as the phone keeps them now.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let reading = self.protocol.read(cx).favorite_stickers(cx);
        cx.spawn(async move |this, cx| match reading.await {
            Ok(stickers) => {
                tracing::info!(count = stickers.len(), "favorite stickers read");
                let _ = this.update(cx, |shelf, cx| shelf.take_favorites(stickers, cx));
            }
            Err(error) => tracing::warn!(%error, "could not read the favorite stickers"),
        })
        .detach();
    }

    /// Takes the favorites as the phone lists them. Those made here that
    /// never reached it, the connection being down, stay and are tried
    /// again: nothing else holds them.
    fn take_favorites(&mut self, mut stickers: Vec<Sticker>, cx: &mut Context<Self>) {
        let waiting = only_here(&self.favorites, &stickers);
        stickers.extend(waiting.iter().cloned());
        self.replace(stickers, true, cx);
        for sticker in waiting {
            self.sync_favorite(sticker, true, cx);
        }
    }

    /// Shows `stickers` as the favorites. Those that come from WhatsApp or
    /// the user (`save`) are kept on disk and get the files they lack: the
    /// ones read from disk come before the connection, which downloads need.
    fn replace(&mut self, stickers: Vec<Sticker>, save: bool, cx: &mut Context<Self>) {
        self.favorites = with_known_sounds(stickers, &self.favorites, &self.heard)
            .into_iter()
            .map(|sticker| self.with_files(sticker))
            .collect();
        if save {
            self.keep();
            self.fetch_missing(cx);
        }
        cx.notify();
    }

    /// Keeps the favorites on disk as they are now.
    fn keep(&self) {
        let kept = self
            .favorites
            .iter()
            .map(|favorite| favorite.sticker.clone())
            .collect();
        self.write(Write::Favorites(kept));
    }

    fn write(&self, write: Write) {
        // The channel is unbounded and the writer lives as long as `self`.
        if self.writes.try_send(write).is_err() {
            tracing::error!("stickers are not being kept: their store is closed");
        }
    }

    /// Every copy kept of the sticker `hash`: among the favorites, and in
    /// each pack holding it.
    fn every_mut(&mut self, hash: &str) -> impl Iterator<Item = &mut KeptSticker> {
        self.favorites
            .iter_mut()
            .chain(self.packs.iter_mut().flat_map(|pack| &mut pack.stickers))
            .filter(move |kept| kept.sticker.hash == hash)
    }

    /// `sticker` with the files of it already here.
    fn with_files(&self, sticker: Sticker) -> KeptSticker {
        let here = |part| Some(self.file_path(&sticker.hash, part)).filter(|file| file.exists());
        KeptSticker {
            file: here(Part::Picture),
            sound_file: sticker.sound.as_ref().and_then(|_| here(Part::Sound)),
            sticker,
        }
    }
}

/// Opens the store at `path`, tells `loaded` what it kept, then keeps each
/// of `writes` in the order they come, so a later one is never undone by
/// an earlier.
async fn keep_writing(
    path: PathBuf,
    writes: async_channel::Receiver<Write>,
    loaded: async_channel::Sender<(Vec<Sticker>, Vec<StoredPack>)>,
) {
    let mut store = match StickerStore::open(&path) {
        Ok(store) => store,
        Err(error) => {
            tracing::warn!(%error, "could not open the stickers kept");
            return;
        }
    };
    match store.load().and_then(|kept| Ok((kept, store.packs()?))) {
        Ok(kept) => {
            if loaded.send(kept).await.is_err() {
                return;
            }
        }
        // Writing over what could not be read would lose it.
        Err(error) => {
            tracing::warn!(%error, "could not read the stickers kept");
            return;
        }
    }
    while let Ok(write) = writes.recv().await {
        let kept = match write {
            Write::Favorites(stickers) => store.save(&stickers),
            Write::Pack(pack) => store.save_pack(&pack),
            Write::PackGone(id) => store.delete_pack(id.0),
        };
        if let Err(error) = kept {
            tracing::warn!(%error, "could not keep a change to the stickers");
        }
    }
}

/// The stickers `event` brings whose link still works: those in messages,
/// live or in the history, and the recent ones a newly linked device is
/// sent. The latest comes last.
fn live_stickers(event: &Event) -> Vec<Sticker> {
    if let Event::HistorySync(history) = event {
        let Some(history) = history.get() else {
            return Vec::new();
        };
        let sent = history
            .conversations
            .iter()
            .flat_map(|conversation| &conversation.messages)
            .filter_map(|entry| entry.message.as_option()?.message.as_option())
            .filter_map(Content::of)
            .filter_map(Sticker::in_content);
        return Sticker::recent(history)
            .into_iter()
            .chain(sent)
            .filter(is_live)
            .collect();
    }
    event
        .messages()
        .filter_map(|inbound| Content::of(&inbound.message))
        .filter_map(Sticker::in_content)
        .filter(is_live)
        .collect()
}

/// Whether WhatsApp's servers still hold `sticker`.
fn is_live(sticker: &Sticker) -> bool {
    !sticker.media.link_expired()
}

/// The favorites `known` made here that the phone's list, `listed`, lacks
/// because they never went up.
fn only_here(known: &[KeptSticker], listed: &[Sticker]) -> Vec<Sticker> {
    known
        .iter()
        .map(|kept| &kept.sticker)
        .filter(|sticker| sticker.media.only_here())
        .filter(|sticker| !listed.iter().any(|other| other.hash == sticker.hash))
        .cloned()
        .collect()
}

/// `stickers`, each with the sound the favorites `known` or the messages
/// `heard` have for it when it comes without one, as WhatsApp's list
/// always does.
fn with_known_sounds(
    mut stickers: Vec<Sticker>,
    known: &[KeptSticker],
    heard: &HashMap<String, Media>,
) -> Vec<Sticker> {
    for sticker in stickers
        .iter_mut()
        .filter(|sticker| sticker.sound.is_none())
    {
        sticker.sound = known
            .iter()
            .find(|favorite| favorite.sticker.hash == sticker.hash)
            .and_then(|favorite| favorite.sticker.sound.clone())
            .or_else(|| heard.get(&sticker.hash).cloned());
    }
    stickers
}

#[cfg(test)]
mod tests {
    use natizap_protocol::{Media, Sticker};

    use super::{HashMap, KeptSticker, only_here, with_known_sounds};

    #[test]
    fn a_favorite_made_here_outlives_a_list_without_it() {
        let kept = |byte: u8, path: &str| KeptSticker {
            sticker: Sticker::of(Media {
                file_sha256: vec![byte; 32],
                direct_path: path.to_owned(),
                ..Media::default()
            }),
            file: None,
            sound_file: None,
        };
        let known = [kept(1, ""), kept(2, "/v/removed-on-the-phone"), kept(3, "")];
        let listed = [kept(3, "/v/went-up").sticker];
        assert_eq!(only_here(&known, &listed), [known[0].sticker.clone()]);
    }

    #[test]
    fn a_list_without_sounds_keeps_the_ones_known() {
        let silent = |byte| {
            Sticker::of(Media {
                file_sha256: vec![byte; 32],
                ..Media::default()
            })
        };
        let sounding = Sticker {
            sound: Some(Media::default()),
            ..silent(1)
        };
        let known = [KeptSticker {
            sticker: sounding.clone(),
            file: None,
            sound_file: None,
        }];
        assert_eq!(
            with_known_sounds(vec![silent(2), silent(1)], &known, &HashMap::new()),
            [silent(2), sounding]
        );
    }

    #[test]
    fn a_sticker_heard_before_it_was_a_favorite_keeps_its_sound() {
        let silent = Sticker::of(Media {
            file_sha256: vec![1],
            ..Media::default()
        });
        let heard = HashMap::from([(silent.hash.clone(), Media::default())]);
        let listed = with_known_sounds(vec![silent], &[], &heard);
        assert_eq!(listed[0].sound, Some(Media::default()));
    }
}
