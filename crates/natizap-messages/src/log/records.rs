//! Reading what the store keeps for callers outside the conversation on
//! screen: a chat's history page by page, and the messages holding a text.

use std::path::PathBuf;

use gpui::{App, AppContext as _, Task};
use natizap_protocol::{ChatId, ContentKind};
use natizap_ui::theme::Theme;

use super::backlog::read;
use super::{MessageLog, OpenChat};
use crate::export::{Export, Words};
use crate::message::Message;
use crate::store::MessageStore;
use crate::text_search::{Case, Kind};

/// A message as the store keeps it, for reading outside a conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageRecord {
    /// The chat address it was filed under.
    pub chat: ChatId,
    /// WhatsApp's id, or a local one while sending.
    pub id: String,
    /// This account sent it.
    pub from_me: bool,
    /// Who sent it, in groups.
    pub sender: Option<ChatId>,
    /// The name the sender chose, in groups.
    pub author: Option<String>,
    /// When, in Unix seconds.
    pub sent_at: i64,
    /// What it carries.
    pub kind: ContentKind,
    /// Its text or caption.
    pub text: Option<String>,
    /// Where its attachment was saved, once downloaded.
    pub file: Option<PathBuf>,
    /// Deleted for everyone.
    pub deleted: bool,
}

impl From<Message> for MessageRecord {
    fn from(message: Message) -> Self {
        Self {
            chat: message.chat,
            id: message.id,
            from_me: message.from_me,
            sender: message.sender,
            author: message.author,
            sent_at: message.sent_at,
            kind: message.kind,
            // What the user keeps of a deleted message is for their eyes,
            // not for the agents and features reading it from here.
            text: message.text.filter(|_| !message.kept.revoked),
            file: message.media_file.filter(|_| !message.kept.revoked),
            deleted: message.deleted || message.kept.revoked,
        }
    }
}

impl MessageLog {
    /// The newest `limit` messages filed under any of `chats`, sent before
    /// the Unix second `before` when given; oldest first. Read off the UI
    /// thread.
    pub fn history(
        &self,
        chats: Vec<ChatId>,
        before: Option<i64>,
        limit: usize,
        cx: &App,
    ) -> Task<Vec<MessageRecord>> {
        let path = self.store_path.clone();
        cx.background_spawn(async move {
            MessageStore::open(&path)
                .and_then(|store| store.history(&chats, before, limit))
                .map_or_else(
                    |error| {
                        tracing::warn!(%error, "could not read a chat's history");
                        Vec::new()
                    },
                    |messages| messages.into_iter().map(MessageRecord::from).collect(),
                )
        })
    }

    /// The messages holding `query`, whatever its case, newest first, at
    /// most `limit`: in `chats` when given, else in every chat.
    pub fn find(
        &self,
        chats: Option<Vec<ChatId>>,
        query: String,
        limit: usize,
        cx: &App,
    ) -> Task<Vec<MessageRecord>> {
        let searching = self.search(chats, query, Case::Insensitive, Kind::Any, limit, cx);
        cx.background_spawn(async move {
            searching
                .await
                .into_iter()
                .map(MessageRecord::from)
                .collect()
        })
    }

    /// The messages `ids` name among those filed under any of `chats`, in
    /// no order; those not kept are missing. Read off the UI thread.
    pub fn records(
        &self,
        chats: Vec<ChatId>,
        ids: Vec<String>,
        cx: &App,
    ) -> Task<Vec<MessageRecord>> {
        let path = self.store_path.clone();
        cx.background_spawn(async move {
            read(&path, |store| store.named(&chats, &ids))
                .into_iter()
                .map(MessageRecord::from)
                .collect()
        })
    }

    /// Writes every message of `chat` into a new folder in `into`, in
    /// `words` and `theme`. Returns the page written.
    pub(crate) fn export(
        &self,
        chat: &OpenChat,
        into: PathBuf,
        words: Words,
        theme: Theme,
        cx: &App,
    ) -> Task<std::io::Result<PathBuf>> {
        let path = self.store_path.clone();
        let addresses = chat.addresses.clone();
        let export = Export {
            title: chat.title.to_string(),
            group: chat.id.is_group(),
            names: std::sync::Arc::clone(&self.names),
            words,
            theme,
        };
        cx.background_spawn(async move {
            // SQLite reads its limit as a signed number.
            let every = usize::MAX >> 1;
            let messages = MessageStore::open(&path)
                .and_then(|store| store.history(&addresses, None, every))
                .map_err(std::io::Error::other)?;
            export.write(&messages, &into)
        })
    }
}
