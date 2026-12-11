//! A copy of every attachment downloaded, kept in a folder the user chose
//! with one folder per chat, so their files can be found by who sent
//! them and outlive natizap's own data.

use std::path::{Path, PathBuf};

use gpui::{AppContext as _, Context};
use natizap_protocol::{ChatId, ContentKind};

use super::MessageLog;
use crate::export::file_name;

impl MessageLog {
    /// The folder downloads are copied into, if the user chose one.
    pub(crate) fn media_copies(&self) -> Option<&Path> {
        self.prefs.media_copies.as_deref()
    }

    /// Copies every download from now on into `folder`, or stops with
    /// `None`, and keeps the choice.
    pub(crate) fn set_media_copies(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        self.prefs.media_copies = folder;
        self.keep_prefs(cx);
    }

    /// Copies `file`, just downloaded from `chat`, into the chosen folder
    /// under `name`, off the UI thread. Stickers are not files to keep.
    pub(super) fn copy_out(
        &self,
        chat: &ChatId,
        kind: ContentKind,
        name: &str,
        file: &Path,
        cx: &mut Context<Self>,
    ) {
        let Some(folder) = self.prefs.media_copies.clone() else {
            return;
        };
        if kind == ContentKind::Sticker {
            return;
        }
        let into = folder.join(file_name(&self.chat_title(chat)));
        let (name, file) = (name.to_owned(), file.to_owned());
        cx.background_spawn(async move {
            if let Err(error) = copy_into(&into, &name, &file) {
                tracing::warn!(%error, into = %into.display(), "could not copy a download");
            }
        })
        .detach();
    }

    /// What `chat` is called: its title when it is on screen, else what
    /// the person is called, else its number.
    fn chat_title(&self, chat: &ChatId) -> String {
        if let Some(open) = self
            .threads
            .values()
            .map(|thread| &thread.open)
            .find(|open| open.addresses.contains(chat))
        {
            return open.title.to_string();
        }
        self.names
            .get(chat)
            .and_then(|name| name.saved.clone().or_else(|| name.chosen.clone()))
            .or_else(|| chat.phone_number().map(|number| format!("+{number}")))
            .unwrap_or_else(|| chat.as_str().to_owned())
    }
}

/// Copies `file` into `folder` as `name`, making the folder if needed. A
/// file already there under that name is never replaced: the copy takes
/// the next free name instead.
fn copy_into(folder: &Path, name: &str, file: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let wanted = Path::new(name);
    let stem = wanted.file_stem().map_or_else(
        || name.to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let extension = wanted
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()));
    let mut target = folder.join(name);
    let mut copy = 1;
    while target.exists() {
        copy += 1;
        target = folder.join(format!(
            "{stem} ({copy}){}",
            extension.as_deref().unwrap_or_default()
        ));
    }
    std::fs::copy(file, &target)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_every_copy_beside_the_others_without_replacing_one() -> std::io::Result<()> {
        let root = std::env::temp_dir().join(format!("natizap-copies-{}", std::process::id()));
        let source = root.join("source.pdf");
        std::fs::create_dir_all(&root)?;
        std::fs::write(&source, b"first")?;
        let chat = root.join(file_name("Ana / work: \"plans\""));

        let first = copy_into(&chat, "plan.pdf", &source)?;
        std::fs::write(&source, b"second")?;
        let second = copy_into(&chat, "plan.pdf", &source)?;

        assert_eq!(chat.file_name(), Some("Ana _ work_ _plans_".as_ref()));
        assert_eq!(first.file_name(), Some("plan.pdf".as_ref()));
        assert_eq!(second.file_name(), Some("plan (2).pdf".as_ref()));
        assert_eq!(std::fs::read(&first)?, b"first");
        assert_eq!(std::fs::read(&second)?, b"second");
        std::fs::remove_dir_all(&root)
    }
}
