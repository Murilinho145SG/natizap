//! The photos and videos of channel posts, downloaded as they come on
//! screen and kept on disk.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use gpui::{AppContext as _, Context, Entity};
use natizap_protocol::{ChatId, ContentKind, Media, Protocol};

/// How many are downloaded at once.
const AT_ONCE: usize = 3;

/// Where one file stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Progress {
    /// Waiting its turn, or coming.
    Coming,
    /// On disk.
    Here(PathBuf),
    /// It could not be downloaded.
    Failed,
}

/// A file to download, and the name it is kept under.
#[derive(Debug, Clone)]
pub(crate) struct Wanted {
    pub(crate) name: String,
    pub(crate) kind: ContentKind,
    pub(crate) media: Media,
}

/// The files of channel posts, by name.
pub(crate) struct PostFiles {
    protocol: Entity<Protocol>,
    dir: PathBuf,
    known: HashMap<String, Progress>,
    waiting: VecDeque<Wanted>,
    running: usize,
}

impl PostFiles {
    /// Keeps the files in `dir`.
    pub(crate) fn new(protocol: Entity<Protocol>, dir: PathBuf) -> Self {
        Self {
            protocol,
            dir,
            known: HashMap::new(),
            waiting: VecDeque::new(),
            running: 0,
        }
    }

    /// Where the file called `name` stands; `None` when it was not wanted
    /// yet.
    pub(crate) fn progress(&self, name: &str) -> Option<&Progress> {
        self.known.get(name)
    }

    /// Downloads `wanted` unless it is here, coming, or failed before.
    pub(crate) fn want(&mut self, wanted: Wanted, cx: &mut Context<Self>) {
        if self.known.contains_key(&wanted.name) {
            return;
        }
        self.known.insert(wanted.name.clone(), Progress::Coming);
        self.waiting.push_back(wanted);
        self.next(cx);
    }

    /// Lets the files that failed be wanted again.
    pub(crate) fn forgive(&mut self) {
        self.known.retain(|_, stands| *stands != Progress::Failed);
    }

    fn next(&mut self, cx: &mut Context<Self>) {
        if self.running >= AT_ONCE {
            return;
        }
        let Some(wanted) = self.waiting.pop_front() else {
            return;
        };
        self.running += 1;
        let path = self.dir.join(&wanted.name);
        cx.spawn(async move |this, cx| {
            let kept = path.clone();
            let here = cx.background_spawn(async move { kept.exists() }).await;
            let landed = if here {
                Ok(())
            } else if wanted.media.link_expired() {
                Err("its link expired".to_owned())
            } else {
                let Ok(downloading) = this.read_with(cx, |files, cx| {
                    let protocol = files.protocol.read(cx);
                    protocol.download(wanted.kind, wanted.media, cx)
                }) else {
                    return;
                };
                match downloading.await {
                    Ok(bytes) => {
                        let path = path.clone();
                        cx.background_spawn(async move { save(&path, &bytes) })
                            .await
                            .map_err(|error| error.to_string())
                    }
                    Err(error) => Err(error.to_string()),
                }
            };
            let stands = match landed {
                Ok(()) => Progress::Here(path),
                Err(error) => {
                    tracing::warn!(%error, "could not download a channel post's file");
                    Progress::Failed
                }
            };
            let _ = this.update(cx, |files, cx| {
                files.known.insert(wanted.name, stands);
                files.running -= 1;
                files.next(cx);
                cx.notify();
            });
        })
        .detach();
        self.next(cx);
    }
}

/// The name `media` of post `server_id` in `channel` is kept under. Part of
/// its hash is in it: a post edited may bring another file.
pub(crate) fn name(channel: &ChatId, server_id: u64, media: &Media, extension: &str) -> String {
    let hash = media
        .file_sha256
        .iter()
        .take(4)
        .fold(0_u32, |hash, byte| hash << 8 | u32::from(*byte));
    format!("{}.{hash:08x}.{extension}", stem(channel, server_id))
}

/// What the names of every file of post `server_id` in `channel` start
/// with, up to the first dot.
pub(crate) fn stem(channel: &ChatId, server_id: u64) -> String {
    let channel: String = channel
        .as_str()
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    format!("{channel}-{server_id}")
}

/// Writes `bytes` whole or not at all: a file cut short would pass for the
/// one wanted from then on.
fn save(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let partial = path.with_extension("part");
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, path)
}

/// Deletes the files in `dir` of posts not among `kept`, the stems of
/// those still in the store when `files` were listed.
pub(crate) fn prune(files: &[PathBuf], kept: &HashSet<String>) {
    for file in files {
        let owner = file
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.split('.').next());
        if owner.is_some_and(|owner| !kept.contains(owner))
            && let Err(error) = std::fs::remove_file(file)
        {
            tracing::warn!(%error, "could not delete a channel post's old file");
        }
    }
}

/// The files in `dir`; none when it is not there yet.
pub(crate) fn list(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_files_of_posts_still_kept() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("natizap-posts-{}", std::process::id()));
        let channel = ChatId::new("123@newsletter");
        let media = Media {
            file_sha256: vec![0xab; 32],
            ..Media::default()
        };
        for (post, extension) in [(1, "mp4"), (1, "still.jpg"), (12, "mp4")] {
            save(&dir.join(name(&channel, post, &media, extension)), b"file")?;
        }
        prune(&list(&dir), &HashSet::from([stem(&channel, 1)]));
        let mut left: Vec<_> = list(&dir)
            .into_iter()
            .filter_map(|path| Some(path.file_name()?.to_str()?.to_owned()))
            .collect();
        left.sort();
        std::fs::remove_dir_all(&dir)?;
        assert_eq!(left, ["123-1.abababab.mp4", "123-1.abababab.still.jpg"]);
        Ok(())
    }
}
