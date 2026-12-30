//! How the user likes the conversation shown, kept in the chat settings
//! file as `key=value` lines, so a key this version does not know stays
//! harmless.

use std::path::{Path, PathBuf};

use natizap_protocol::ContentKind;

use super::typing::TypingLook;
use crate::store::Keeping;

/// What draws behind the messages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Backdrop {
    /// The pane's colour alone.
    #[default]
    Plain,
    /// A faint grid of dots.
    Dots,
}

impl Backdrop {
    const ALL: [Self; 2] = [Self::Plain, Self::Dots];

    fn key(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Dots => "dots",
        }
    }
}

/// The language voice notes are transcribed in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SpeechLanguage {
    /// Told from each note, which goes wrong on short ones.
    #[default]
    Auto,
    Portuguese,
    English,
    Spanish,
}

impl SpeechLanguage {
    pub(crate) const ALL: [Self; 4] = [Self::Auto, Self::Portuguese, Self::English, Self::Spanish];

    fn key(self) -> &'static str {
        self.code().unwrap_or("auto")
    }

    /// The ISO 639-1 code the speech model takes, `None` to tell it.
    pub(crate) fn code(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Portuguese => Some("pt"),
            Self::English => Some("en"),
            Self::Spanish => Some("es"),
        }
    }

    /// How the settings name it, each in its own language.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Portuguese => "Português",
            Self::English => "English",
            Self::Spanish => "Español",
        }
    }
}

/// Which media downloads as soon as it shows in a chat; the rest waits for
/// a click, as the phone's automatic download settings do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AutoDownload {
    /// Photos.
    pub(crate) photos: bool,
    /// Stickers.
    pub(crate) stickers: bool,
    /// GIFs, video notes and short videos with nothing else to show.
    pub(crate) videos: bool,
}

impl Default for AutoDownload {
    fn default() -> Self {
        Self {
            photos: true,
            stickers: true,
            videos: true,
        }
    }
}

impl AutoDownload {
    /// Whether media of `kind` downloads as soon as it shows.
    pub(crate) fn takes(self, kind: ContentKind) -> bool {
        match kind {
            ContentKind::Photo => self.photos,
            ContentKind::Sticker => self.stickers,
            ContentKind::Video => self.videos,
            _ => false,
        }
    }

    fn parse(value: &str) -> Self {
        let kinds: Vec<&str> = value.split(',').map(str::trim).collect();
        Self {
            photos: kinds.contains(&"photos"),
            stickers: kinds.contains(&"stickers"),
            videos: kinds.contains(&"videos"),
        }
    }

    fn key(self) -> String {
        [
            (self.photos, "photos"),
            (self.stickers, "stickers"),
            (self.videos, "videos"),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect::<Vec<_>>()
        .join(",")
    }
}

/// Every chat setting, read and written together.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ChatPrefs {
    pub(super) typing: TypingLook,
    pub(super) backdrop: Backdrop,
    /// Messages wait a moment before going, so they can be taken back.
    pub(super) undo_send: bool,
    /// The language voice notes are transcribed in.
    pub(super) speech: SpeechLanguage,
    /// Misspelled words are underlined in the composer.
    pub(super) spell_check: bool,
    /// Photos are read, so a search finds them by their words.
    pub(super) photo_text: bool,
    /// Which media downloads as soon as it shows.
    pub(super) auto_download: AutoDownload,
    /// The folder every download is copied into, one folder per chat.
    pub(super) media_copies: Option<PathBuf>,
    /// What stays readable of messages edited or deleted for everyone.
    pub(super) keeping: Keeping,
}

impl ChatPrefs {
    /// The settings kept at `path`; the defaults for any it keeps none of.
    pub(super) fn read(path: &Path) -> Self {
        Self::parse(&std::fs::read_to_string(path).unwrap_or_default())
    }

    fn parse(text: &str) -> Self {
        let value = |wanted: &str| {
            text.lines()
                .filter_map(|line| line.split_once('='))
                .find(|(key, _)| key.trim() == wanted)
                .map(|(_, value)| value.trim().to_owned())
        };
        Self {
            typing: value("typing")
                .and_then(|value| TypingLook::ALL.into_iter().find(|look| look.key() == value))
                .unwrap_or_default(),
            backdrop: value("backdrop")
                .and_then(|value| Backdrop::ALL.into_iter().find(|look| look.key() == value))
                .unwrap_or_default(),
            undo_send: value("undo").is_some_and(|value| value == "on"),
            speech: value("speech")
                .and_then(|value| {
                    SpeechLanguage::ALL
                        .into_iter()
                        .find(|language| language.key() == value)
                })
                .unwrap_or_default(),
            // On unless turned off, files written before it existed too.
            spell_check: value("spelling").is_none_or(|value| value != "off"),
            photo_text: value("photo_text").is_some_and(|value| value == "on"),
            // Everything, as before the setting existed, until it is written.
            auto_download: value("autodownload")
                .map_or_else(AutoDownload::default, |value| AutoDownload::parse(&value)),
            media_copies: value("media_copies")
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from),
            keeping: Keeping {
                deleted: value("keep_deleted").is_some_and(|value| value == "on"),
                edits: value("keep_edits").is_some_and(|value| value == "on"),
            },
        }
    }

    /// The file's text.
    pub(super) fn format(&self) -> String {
        format!(
            "typing={}\nbackdrop={}\nundo={}\nspeech={}\nspelling={}\nphoto_text={}\nautodownload={}\nmedia_copies={}\nkeep_deleted={}\nkeep_edits={}\n",
            self.typing.key(),
            self.backdrop.key(),
            if self.undo_send { "on" } else { "off" },
            self.speech.key(),
            if self.spell_check { "on" } else { "off" },
            if self.photo_text { "on" } else { "off" },
            self.auto_download.key(),
            self.media_copies
                .as_deref()
                .map_or_else(String::new, |folder| folder.display().to_string()),
            if self.keeping.deleted { "on" } else { "off" },
            if self.keeping.edits { "on" } else { "off" },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_what_it_writes_and_defaults_the_rest() {
        let prefs = ChatPrefs {
            typing: TypingLook::FacesOnly,
            backdrop: Backdrop::Dots,
            undo_send: true,
            speech: SpeechLanguage::Portuguese,
            spell_check: false,
            photo_text: true,
            auto_download: AutoDownload {
                photos: false,
                stickers: true,
                videos: false,
            },
            media_copies: Some(PathBuf::from("/home/ana/WhatsApp files=all")),
            keeping: Keeping {
                deleted: true,
                edits: false,
            },
        };
        assert_eq!(ChatPrefs::parse(&prefs.format()), prefs);
        // Files written before the backdrop existed.
        assert_eq!(
            ChatPrefs::parse("typing=faces\n"),
            ChatPrefs {
                typing: TypingLook::FacesOnly,
                backdrop: Backdrop::Plain,
                undo_send: false,
                speech: SpeechLanguage::Auto,
                spell_check: true,
                photo_text: false,
                auto_download: AutoDownload::default(),
                media_copies: None,
                keeping: Keeping::default(),
            }
        );
        // Every kind turned off is kept as such, not read back as the default.
        let none = ChatPrefs {
            auto_download: AutoDownload {
                photos: false,
                stickers: false,
                videos: false,
            },
            ..ChatPrefs::default()
        };
        assert_eq!(ChatPrefs::parse(&none.format()), none);
    }
}
