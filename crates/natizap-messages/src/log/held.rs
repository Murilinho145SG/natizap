//! Messages held back a moment before they go, with undo send on, so they
//! can be taken back. Held by the log, which outlives the window: closing
//! it does not lose a message on its way.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{Context, Task};
use natizap_playback::{Heard, NoteTake};
use natizap_protocol::{ChatId, ContentKind, Media, Reply, Sticker};

use super::MessageLog;

/// How long a message waits before it goes.
const HELD_FOR: Duration = Duration::from_secs(5);

/// What a message written in a conversation carries.
#[derive(Debug)]
pub(crate) enum Parcel {
    Text {
        text: String,
        mentions: Vec<ChatId>,
    },
    Sticker {
        sticker: Box<Sticker>,
        /// Where its picture is, or will be once downloaded.
        file: Option<PathBuf>,
        sound_file: Option<PathBuf>,
    },
    Gif {
        media: Box<Media>,
        file: Option<PathBuf>,
    },
    Voice(Heard),
    Note(NoteTake),
}

impl Parcel {
    /// What kind of message it makes.
    pub(crate) fn kind(&self) -> ContentKind {
        match self {
            Self::Text { .. } => ContentKind::Text,
            Self::Sticker { .. } => ContentKind::Sticker,
            Self::Gif { .. } | Self::Note(_) => ContentKind::Video,
            Self::Voice(_) => ContentKind::VoiceMessage,
        }
    }
}

/// A message waiting to go.
#[derive(Debug)]
pub(crate) struct Held {
    pub(crate) chat: ChatId,
    pub(crate) parcel: Parcel,
    pub(crate) reply: Option<Reply>,
    _timer: Task<()>,
}

impl MessageLog {
    /// Sends `parcel` to `chat`, replying to `reply`: after a moment in
    /// which it can be taken back with undo send on, or else at once. A
    /// message already held goes first.
    pub(crate) fn post(
        &mut self,
        chat: ChatId,
        parcel: Parcel,
        reply: Option<Reply>,
        cx: &mut Context<Self>,
    ) {
        self.send_held(cx);
        if !self.undo_send() {
            self.send_parcel(chat, parcel, reply, cx);
            return;
        }
        let timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HELD_FOR).await;
            let _ = this.update(cx, Self::send_held);
        });
        self.held = Some(Held {
            chat,
            parcel,
            reply,
            _timer: timer,
        });
        cx.notify();
    }

    fn send_parcel(
        &mut self,
        chat: ChatId,
        parcel: Parcel,
        reply: Option<Reply>,
        cx: &mut Context<Self>,
    ) {
        match parcel {
            Parcel::Text { text, mentions } => {
                self.send_text(chat, text, reply, &mentions, cx).detach();
            }
            Parcel::Sticker {
                sticker,
                file,
                sound_file,
            } => self.send_sticker(chat, *sticker, file, sound_file, reply, cx),
            Parcel::Gif { media, file } => self.send_gif(chat, *media, file, reply, cx),
            Parcel::Voice(heard) => self.send_voice(chat, heard, reply, cx),
            Parcel::Note(take) => self.send_note(chat, take, reply, cx),
        }
    }

    /// Sends the message held back, if one is, at once.
    pub(crate) fn send_held(&mut self, cx: &mut Context<Self>) {
        let Some(held) = self.held.take() else {
            return;
        };
        self.send_parcel(held.chat, held.parcel, held.reply, cx);
        cx.notify();
    }

    /// Takes the held message back, unsent.
    pub(crate) fn take_held(&mut self, cx: &mut Context<Self>) -> Option<Held> {
        let held = self.held.take()?;
        cx.notify();
        Some(held)
    }

    /// The message held back, if one is.
    pub(crate) fn held(&self) -> Option<&Held> {
        self.held.as_ref()
    }
}
