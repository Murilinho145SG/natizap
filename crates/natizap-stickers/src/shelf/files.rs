//! The files of the stickers kept: downloaded one at a time, and where
//! each is.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::Context;
use gpui::prelude::*;
use natizap_protocol::{ContentKind, Media, Sticker};

use super::{KeptSticker, StickerShelf};

/// The first pause after a download fails, doubled after each failure in
/// a row: failures make the client ask WhatsApp for a new media connection,
/// and too many of those rate-limit the whole account.
pub(super) const FIRST_PAUSE: Duration = Duration::from_secs(5);
/// The longest pause after failures in a row.
const LONGEST_PAUSE: Duration = Duration::from_secs(300);

/// The files a sticker is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Part {
    Picture,
    Sound,
}

/// A favorite's file to download.
#[derive(Debug)]
pub(super) struct Wanted {
    hash: String,
    part: Part,
    media: Media,
}

impl StickerShelf {
    /// Queues the files of the stickers kept that are not here yet, the
    /// newest favorites first, as the picker shows them. Those whose link expired are left
    /// out: WhatsApp's servers no longer hold them, only the phone does.
    pub(super) fn fetch_missing(&mut self, cx: &mut Context<Self>) {
        let missing: Vec<Wanted> = self
            .favorites
            .iter()
            .rev()
            .chain(self.packs.iter().flat_map(|pack| &pack.stickers))
            .flat_map(
                |KeptSticker {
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
                            shelf.found(&hash, part, &path, cx);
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

    /// Shows the sticker `hash` with the `part` of it now at `file`.
    pub(super) fn found(&mut self, hash: &str, part: Part, file: &Path, cx: &mut Context<Self>) {
        for kept in self.every_mut(hash) {
            match part {
                Part::Picture => kept.file = Some(file.to_owned()),
                Part::Sound => kept.sound_file = Some(file.to_owned()),
            }
        }
        cx.notify();
    }

    /// Where `sticker`'s file is kept, once it is here: a message sent
    /// before it arrives shows it from there as soon as it does.
    #[must_use]
    pub fn file_for(&self, sticker: &Sticker) -> PathBuf {
        self.file_path(&sticker.hash, Part::Picture)
    }

    /// Where the `part` of the sticker `hash` is kept.
    pub(super) fn file_path(&self, hash: &str, part: Part) -> PathBuf {
        file_path_in(&self.dir, hash, part)
    }
}

/// Where the `part` of the sticker `hash` is kept in `dir`: its hash, made
/// safe for a file name.
pub(crate) fn file_path_in(dir: &Path, hash: &str, part: Part) -> PathBuf {
    let name: String = hash
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    match part {
        Part::Picture => dir.join(format!("{name}.webp")),
        Part::Sound => dir.join(format!("{name}.ogg")),
    }
}

pub(super) fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    }
    std::fs::write(path, bytes).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Part, file_path_in};

    #[test]
    fn names_files_safely_by_hash() {
        assert_eq!(
            file_path_in(Path::new("/stickers"), "ab+c/d==", Part::Picture),
            Path::new("/stickers/ab_c_d__.webp")
        );
    }
}
