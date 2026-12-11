//! A chat written out to keep or hand on: a page to open in any browser,
//! with its photos, videos and voice notes beside it, and plain text in
//! the layout WhatsApp's own export uses, which other tools read.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Local};
use natizap_protocol::{ChatId, ContentKind, PersonName};
use natizap_ui::theme::Theme;

use crate::authors::{Members, Senders, Tint};
use crate::message::Message;

/// The words an export is written with, in the interface's language,
/// read before the work leaves the UI thread.
#[derive(Debug, Clone)]
pub(crate) struct Words {
    /// What this account is called.
    pub(crate) you: &'static str,
    /// What a message deleted for everyone says.
    pub(crate) deleted: &'static str,
    /// Each kind's name, where its content cannot be written.
    pub(crate) kinds: Vec<(ContentKind, &'static str)>,
    /// Beside an attachment's file name.
    pub(crate) attached: &'static str,
}

impl Words {
    fn kind(&self, kind: ContentKind) -> &'static str {
        self.kinds
            .iter()
            .find(|(each, _)| *each == kind)
            .map_or(kind.label(), |(_, word)| word)
    }
}

/// One chat to write out.
#[derive(Debug, Clone)]
pub(crate) struct Export {
    pub(crate) title: String,
    /// Whether it is a group, whose messages name their senders.
    pub(crate) group: bool,
    pub(crate) names: Arc<HashMap<ChatId, PersonName>>,
    pub(crate) words: Words,
    pub(crate) theme: Theme,
}

impl Export {
    /// Writes `messages`, oldest first, into a new folder in `into`.
    /// Returns the page written.
    pub(crate) fn write(&self, messages: &[Message], into: &Path) -> std::io::Result<PathBuf> {
        let folder = free_folder(into, &file_name(&self.title));
        let media = folder.join("media");
        fs::create_dir_all(&media)?;
        let members = Members {
            names: Arc::clone(&self.names),
            ..Members::default()
        };
        let senders = Senders::of(messages, &members);
        let mut lines = Vec::with_capacity(messages.len());
        for message in messages {
            let file = message
                .media_file
                .as_deref()
                .filter(|file| file.is_file())
                .and_then(|file| copy_into(file, &media));
            let who = if message.from_me {
                self.words.you.to_owned()
            } else if self.group {
                message.sender.as_ref().map_or_else(
                    || self.title.clone(),
                    |sender| senders.name_of(sender).to_string(),
                )
            } else {
                self.title.clone()
            };
            let tint = message
                .sender
                .as_ref()
                .map(|sender| Tint::person(sender.as_str()).of(self.theme));
            lines.push(Line {
                at: DateTime::from_timestamp(message.sent_at, 0)
                    .map_or_else(DateTime::default, |at| at.with_timezone(&Local)),
                who,
                tint,
                mine: message.from_me,
                kind: message.kind,
                text: if message.deleted {
                    Some(self.words.deleted.to_owned())
                } else {
                    message.text.clone()
                },
                file,
            });
        }
        fs::write(folder.join("chat.txt"), self.text(&lines))?;
        let page = folder.join("chat.html");
        fs::write(&page, self.page(&lines))?;
        Ok(page)
    }

    /// `02/12/2026 09:30 - Name: text`, as WhatsApp writes its exports.
    fn text(&self, lines: &[Line]) -> String {
        let mut text = String::new();
        for line in lines {
            let mut said = line.text.clone().unwrap_or_default();
            if let Some(file) = &line.file {
                let attached = format!("{file} ({})", self.words.attached);
                said = if said.is_empty() {
                    attached
                } else {
                    format!("{attached}\n{said}")
                };
            } else if said.is_empty() {
                said = format!("<{}>", self.words.kind(line.kind));
            }
            let _ = writeln!(
                text,
                "{} - {}: {said}",
                line.at.format("%d/%m/%Y %H:%M"),
                line.who
            );
        }
        text
    }

    /// The chat as a page, in the colours of the theme in use.
    fn page(&self, lines: &[Line]) -> String {
        let theme = self.theme;
        let mut body = String::new();
        let mut day = None;
        for line in lines {
            let today = line.at.date_naive();
            if day != Some(today) {
                day = Some(today);
                let _ = write!(
                    body,
                    "<div class=day><span>{}</span></div>",
                    today.format("%d/%m/%Y")
                );
            }
            let side = if line.mine { "mine" } else { "theirs" };
            let _ = write!(body, "<div class=\"bubble {side}\">");
            if self.group && !line.mine {
                let tint = line
                    .tint
                    .map_or_else(String::new, |tint| format!(" style=\"color:#{tint:06x}\""));
                let _ = write!(body, "<div class=who{tint}>{}</div>", escape(&line.who));
            }
            match (&line.file, line.kind) {
                (Some(file), ContentKind::Photo | ContentKind::Sticker) => {
                    let _ = write!(body, "<img src=\"media/{0}\" alt=\"{0}\">", escape(file));
                }
                (Some(file), ContentKind::Video) => {
                    let _ = write!(
                        body,
                        "<video controls src=\"media/{}\"></video>",
                        escape(file)
                    );
                }
                (Some(file), ContentKind::VoiceMessage | ContentKind::Audio) => {
                    let _ = write!(
                        body,
                        "<audio controls src=\"media/{}\"></audio>",
                        escape(file)
                    );
                }
                (Some(file), _) => {
                    let _ = write!(body, "<a href=\"media/{0}\">{0}</a>", escape(file));
                }
                (None, kind) if line.text.is_none() => {
                    let _ = write!(body, "<i>{}</i>", escape(self.words.kind(kind)));
                }
                (None, _) => {}
            }
            if let Some(text) = &line.text {
                let _ = write!(body, "<p>{}</p>", escape(text).replace('\n', "<br>"));
            }
            let _ = write!(body, "<time>{}</time></div>", line.at.format("%H:%M"));
        }
        let hex = |color: u32| format!("#{color:06x}");
        format!(
            "<!doctype html><html><head><meta charset=utf-8>\
             <meta name=viewport content=\"width=device-width\"><title>{title}</title><style>\
             body{{margin:0;background:{pane};color:{text};font:15px/1.4 system-ui,sans-serif}}\
             header{{position:sticky;top:0;background:{panel};padding:14px 20px;font-weight:600;\
             border-bottom:1px solid {line}}}\
             main{{max-width:760px;margin:0 auto;padding:12px 16px 40px;display:flex;flex-direction:column}}\
             .day{{text-align:center;margin:14px 0 6px}}\
             .day span{{background:{panel};color:{muted};font-size:12px;padding:3px 12px;border-radius:99px}}\
             .bubble{{max-width:75%;margin:2px 0;padding:6px 10px;border-radius:10px;background:{incoming}}}\
             .mine{{align-self:flex-end;background:{outgoing}}}\
             .who{{color:{accent};font-size:13px;font-weight:600}}\
             p{{margin:2px 0;white-space:pre-wrap;overflow-wrap:anywhere}}\
             img,video{{display:block;max-width:100%;max-height:420px;border-radius:6px;margin:2px 0}}\
             a{{color:{link}}}time{{display:block;text-align:right;color:{muted};font-size:11px}}\
             </style></head><body><header>{title}</header><main>{body}</main></body></html>",
            title = escape(&self.title),
            pane = hex(theme.pane),
            panel = hex(theme.panel),
            incoming = hex(theme.incoming),
            outgoing = hex(theme.outgoing),
            line = hex(theme.line),
            text = hex(theme.text),
            muted = hex(theme.muted),
            accent = hex(theme.accent),
            link = hex(theme.link),
        )
    }
}

/// One message as the export writes it.
struct Line {
    at: DateTime<Local>,
    who: String,
    /// The colour their name is drawn in, in groups.
    tint: Option<u32>,
    mine: bool,
    kind: ContentKind,
    text: Option<String>,
    /// Its attachment's name in the export's media folder.
    file: Option<String>,
}

/// Copies `file` into `media`, returning its name there.
fn copy_into(file: &Path, media: &Path) -> Option<String> {
    let name = file.file_name()?.to_string_lossy().into_owned();
    match fs::copy(file, media.join(&name)) {
        Ok(_) => Some(name),
        Err(error) => {
            tracing::warn!(%error, file = %file.display(), "could not copy an attachment");
            None
        }
    }
}

/// `title` made safe as a file name on every system.
pub(crate) fn file_name(title: &str) -> String {
    let name: String = title
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let name = name.trim().trim_matches('.');
    if name.is_empty() {
        "chat".to_owned()
    } else {
        name.to_owned()
    }
}

/// A folder named after `name` in `into` that does not exist yet.
fn free_folder(into: &Path, name: &str) -> PathBuf {
    let first = into.join(format!("{name} - natizap"));
    if !first.exists() {
        return first;
    }
    (2..10_000)
        .map(|n| into.join(format!("{name} - natizap ({n})")))
        .find(|folder| !folder.exists())
        .unwrap_or(first)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::text_message;

    fn export(group: bool) -> Export {
        Export {
            title: "Ana / Bia".into(),
            group,
            names: Arc::default(),
            words: Words {
                you: "You",
                deleted: "This message was deleted",
                kinds: Vec::new(),
                attached: "file attached",
            },
            theme: natizap_ui::theme::NATIVE[0].1,
        }
    }

    #[test]
    fn writes_text_as_whatsapp_does_and_a_page_beside_it() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("natizap-export-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir)?;
        let mut deleted = text_message("2", 1_000_060, false, "gone");
        deleted.deleted = true;
        let messages = [text_message("1", 1_000_000, true, "<b>hi</b>"), deleted];
        let page = export(false).write(&messages, &dir)?;
        assert_eq!(
            page.parent(),
            Some(dir.join("Ana _ Bia - natizap").as_path())
        );
        let text = fs::read_to_string(dir.join("Ana _ Bia - natizap").join("chat.txt"))?;
        let lines: Vec<&str> = text.lines().map(|line| &line[19..]).collect();
        assert_eq!(
            lines,
            ["You: <b>hi</b>", "Ana / Bia: This message was deleted"]
        );
        let html = fs::read_to_string(&page)?;
        assert!(html.contains("&lt;b&gt;hi&lt;/b&gt;"));
        assert!(!html.contains("<b>hi"));
        // A second export of the same chat keeps the first.
        let again = export(false).write(&messages, &dir)?;
        assert_ne!(again, page);
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
