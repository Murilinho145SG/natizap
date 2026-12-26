//! The favorite stickers: read from WhatsApp each time the connection comes
//! up, kept on disk in between, with their files downloaded for showing.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{Context, Entity, Task};
use natizap_protocol::whatsapp_rust::prelude::{Event, EventKind};
use natizap_protocol::{Content, ContentKind, Media, Protocol, Sticker};

use crate::store::StickerStore;

/// The first pause after a download fails, doubled after each failure in
/// a row: failures make the client ask WhatsApp for a new media connection,
/// and too many of those rate-limit the whole account.
const FIRST_PAUSE: Duration = Duration::from_secs(5);
/// The longest pause after failures in a row.
const LONGEST_PAUSE: Duration = Duration::from_secs(300);

/// A favorite sticker, and its file once downloaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Favorite {
    /// The sticker.
    pub sticker: Sticker,
    /// Where its file is, once here.
    pub file: Option<PathBuf>,
    /// Where its sound is, once here, when it has one.
    pub sound_file: Option<PathBuf>,
}

impl Favorite {
    /// Whether it can be sent: from its file, or by its link while that
    /// still works.
    #[must_use]
    pub fn sendable(&self) -> bool {
        self.file.is_some() || !self.sticker.media.link_expired()
    }
}

/// The files a sticker is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Picture,
    Sound,
}

/// A favorite's file to download.
#[derive(Debug)]
struct Wanted {
    hash: String,
    part: Part,
    media: Media,
}

/// The account's favorite stickers, as its phone keeps them. Notifies
/// observers when they change.
pub struct StickerShelf {
    protocol: Entity<Protocol>,
    store_path: PathBuf,
    /// Where sticker files are kept.
    dir: PathBuf,
    favorites: Vec<Favorite>,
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
    _tasks: [Task<()>; 3],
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
        let reading = store_path.clone();
        let loading = cx.spawn(async move |this, cx| {
            let kept = cx
                .background_spawn(async move { StickerStore::open(&reading)?.load() })
                .await;
            match kept {
                Ok(kept) => {
                    let _ = this.update(cx, |shelf, cx| shelf.replace(kept, false, cx));
                }
                Err(error) => tracing::warn!(%error, "could not read the favorite stickers"),
            }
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
            store_path,
            dir,
            favorites: Vec::new(),
            heard: HashMap::new(),
            fetching: HashSet::new(),
            queue: VecDeque::new(),
            busy: false,
            pause: FIRST_PAUSE,
            linked: false,
            _tasks: [loading, refreshing, hearing],
        }
    }

    /// The favorites, newest first, as the phone shows them.
    pub fn favorites(&self) -> impl Iterator<Item = &Favorite> {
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
        // A file a message brought is copied rather than downloaded again,
        // off the UI thread.
        let copying = file
            .filter(|_| favorite)
            .map(|file| (file, self.file_path(&sticker.hash, Part::Picture)))
            .filter(|_| self.fetching.insert((sticker.hash.clone(), Part::Picture)));
        self.replace(stickers, true, cx);
        if let Some((from, to)) = copying {
            let hash = sticker.hash.clone();
            cx.spawn(async move |this, cx| {
                let kept = to.clone();
                let copied = cx
                    .background_spawn(async move {
                        let bytes = std::fs::read(&from).map_err(|error| error.to_string())?;
                        save(&kept, &bytes)
                    })
                    .await;
                let _ = this.update(cx, |shelf, cx| {
                    let copy = (hash, Part::Picture);
                    shelf.fetching.remove(&copy);
                    match copied {
                        Ok(()) => shelf.found(&copy.0, copy.1, to, cx),
                        // Downloaded instead.
                        Err(_) => shelf.fetch_missing(cx),
                    }
                });
            })
            .detach();
        }
        let syncing = self
            .protocol
            .read(cx)
            .set_favorite_sticker(sticker, favorite, cx);
        cx.background_spawn(async move {
            if let Err(error) = syncing.await {
                tracing::warn!(%error, "favorite sticker not synced to the other devices");
            }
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
            let Some(favorite) = self
                .favorites
                .iter_mut()
                .find(|favorite| favorite.sticker.hash == sticker.hash)
            else {
                continue;
            };
            if favorite.file.is_none() {
                favorite.sticker.media = sticker.media;
                found = true;
            }
            if favorite.sound_file.is_none() && sticker.sound.is_some() {
                favorite.sticker.sound = sticker.sound;
                heard = true;
            }
        }
        if heard {
            self.keep(cx);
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
                let _ = this.update(cx, |shelf, cx| shelf.replace(stickers, true, cx));
            }
            Err(error) => tracing::warn!(%error, "could not read the favorite stickers"),
        })
        .detach();
    }

    /// Shows `stickers` as the favorites. Those that come from WhatsApp or
    /// the user (`save`) are kept on disk and get the files they lack: the
    /// ones read from disk come before the connection, which downloads need.
    fn replace(&mut self, stickers: Vec<Sticker>, save: bool, cx: &mut Context<Self>) {
        self.favorites = with_known_sounds(stickers, &self.favorites, &self.heard)
            .into_iter()
            .map(|sticker| {
                let here =
                    |part| Some(self.file_path(&sticker.hash, part)).filter(|file| file.exists());
                Favorite {
                    file: here(Part::Picture),
                    sound_file: sticker.sound.as_ref().and_then(|_| here(Part::Sound)),
                    sticker,
                }
            })
            .collect();
        if save {
            self.keep(cx);
            self.fetch_missing(cx);
        }
        cx.notify();
    }

    /// Keeps the favorites on disk as they are now.
    fn keep(&self, cx: &Context<Self>) {
        let path = self.store_path.clone();
        let kept: Vec<Sticker> = self
            .favorites
            .iter()
            .map(|favorite| favorite.sticker.clone())
            .collect();
        cx.background_spawn(async move {
            if let Err(error) = StickerStore::open(&path).and_then(|mut store| store.save(&kept)) {
                tracing::warn!(%error, "could not keep the favorite stickers");
            }
        })
        .detach();
    }

    /// Queues the files of the favorites that are not here yet, newest
    /// first, as the picker shows them. Those whose link expired are left
    /// out: WhatsApp's servers no longer hold them, only the phone does.
    fn fetch_missing(&mut self, cx: &mut Context<Self>) {
        let missing: Vec<Wanted> = self
            .favorites
            .iter()
            .rev()
            .flat_map(
                |Favorite {
                     sticker,
                     file,
                     sound_file,
                 }| {
                    let picture = file.is_none().then_some((Part::Picture, &sticker.media));
                    let sound = sticker.sound.as_ref().filter(|_| sound_file.is_none());
                    picture
                        .into_iter()
                        .chain(sound.map(|sound| (Part::Sound, sound)))
                        .map(|(part, media)| (&sticker.hash, part, media))
                },
            )
            .filter(|(_, _, media)| !media.link_expired())
            .filter(|(hash, part, _)| self.fetching.insert(((*hash).clone(), *part)))
            .map(|(hash, part, media)| Wanted {
                hash: hash.clone(),
                part,
                media: media.clone(),
            })
            .collect();
        self.queue.extend(missing);
        self.pump(cx);
    }

    /// Downloads the next queued file, one at a time, resting after a
    /// failure before the next.
    fn pump(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(Wanted { hash, part, media }) = self.queue.pop_front() else {
            return;
        };
        self.busy = true;
        let path = self.file_path(&hash, part);
        let kind = match part {
            Part::Picture => ContentKind::Sticker,
            Part::Sound => ContentKind::Audio,
        };
        let downloading = self.protocol.read(cx).download(kind, media, cx);
        cx.spawn(async move |this, cx| {
            let saved = match downloading.await {
                Ok(bytes) => {
                    let path = path.clone();
                    cx.background_spawn(async move { save(&path, &bytes) })
                        .await
                }
                Err(error) => Err(error.to_string()),
            };
            let rest = this
                .update(cx, |shelf, cx| {
                    shelf.fetching.remove(&(hash.clone(), part));
                    match saved {
                        Ok(()) => {
                            shelf.pause = FIRST_PAUSE;
                            shelf.found(&hash, part, path, cx);
                            None
                        }
                        Err(error) => {
                            tracing::warn!(
                                %error,
                                sticker = hash,
                                ?part,
                                "could not download a favorite sticker"
                            );
                            let rest = shelf.pause;
                            shelf.pause = (rest * 2).min(LONGEST_PAUSE);
                            Some(rest)
                        }
                    }
                })
                .ok()
                .flatten();
            if let Some(rest) = rest {
                cx.background_executor().timer(rest).await;
            }
            let _ = this.update(cx, |shelf, cx| {
                shelf.busy = false;
                shelf.pump(cx);
            });
        })
        .detach();
    }

    /// Shows the favorite `hash` with the `part` of it now at `file`.
    fn found(&mut self, hash: &str, part: Part, file: PathBuf, cx: &mut Context<Self>) {
        if let Some(favorite) = self
            .favorites
            .iter_mut()
            .find(|favorite| favorite.sticker.hash == hash)
        {
            match part {
                Part::Picture => favorite.file = Some(file),
                Part::Sound => favorite.sound_file = Some(file),
            }
            cx.notify();
        }
    }

    /// Where `sticker`'s file is kept, once it is here: a message sent
    /// before it arrives shows it from there as soon as it does.
    #[must_use]
    pub fn file_for(&self, sticker: &Sticker) -> PathBuf {
        self.file_path(&sticker.hash, Part::Picture)
    }

    /// Where the `part` of the sticker `hash` is kept.
    fn file_path(&self, hash: &str, part: Part) -> PathBuf {
        file_path_in(&self.dir, hash, part)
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

/// `stickers`, each with the sound the favorites `known` or the messages
/// `heard` have for it when it comes without one, as WhatsApp's list
/// always does.
fn with_known_sounds(
    mut stickers: Vec<Sticker>,
    known: &[Favorite],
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

/// Where the `part` of the sticker `hash` is kept in `dir`: its hash, made
/// safe for a file name.
fn file_path_in(dir: &Path, hash: &str, part: Part) -> PathBuf {
    let name: String = hash
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    match part {
        Part::Picture => dir.join(format!("{name}.webp")),
        Part::Sound => dir.join(format!("{name}.ogg")),
    }
}

fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    }
    std::fs::write(path, bytes).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use natizap_protocol::{Media, Sticker};

    use super::{Favorite, HashMap, Part, file_path_in, with_known_sounds};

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
        let known = [Favorite {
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

    #[test]
    fn names_files_safely_by_hash() {
        assert_eq!(
            file_path_in(Path::new("/stickers"), "ab+c/d==", Part::Picture),
            Path::new("/stickers/ab_c_d__.webp")
        );
    }
}
