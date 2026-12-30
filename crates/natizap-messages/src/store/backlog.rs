//! What the message store kept that other features show too: status
//! updates and missed calls, stored as messages before those features had
//! a store of their own, and the stickers that came with a sound.

use natizap_protocol::ChatId;
use rusqlite::{params, params_from_iter};

use super::{MessageStore, message_from_row};
use crate::message::Message;

impl MessageStore {
    /// The messages `ids` name among those filed under any of `chats`.
    pub(crate) fn named(&self, chats: &[ChatId], ids: &[String]) -> rusqlite::Result<Vec<Message>> {
        let marks = |count: usize| vec!["?"; count].join(", ");
        self.connection
            .prepare(&format!(
                "SELECT * FROM messages WHERE chat IN ({}) AND id IN ({})",
                marks(chats.len()),
                marks(ids.len())
            ))?
            .query_map(
                params_from_iter(
                    chats
                        .iter()
                        .map(ChatId::as_str)
                        .chain(ids.iter().map(String::as_str)),
                ),
                message_from_row,
            )?
            .collect()
    }

    /// The status updates received since `since`, oldest first.
    pub(crate) fn statuses_since(&self, since: i64) -> rusqlite::Result<Vec<Message>> {
        self.connection
            .prepare(
                "SELECT * FROM messages WHERE chat = 'status@broadcast' AND deleted = 0
                 AND sent_at >= ?1 ORDER BY sent_at",
            )?
            .query_map(params![since], message_from_row)?
            .collect()
    }

    /// Every missed call kept in a chat, newest first.
    pub(crate) fn missed_calls(&self) -> rusqlite::Result<Vec<Message>> {
        self.connection
            .prepare(
                "SELECT * FROM messages WHERE kind IN ('Missed voice call', 'Missed video call')
                 ORDER BY sent_at DESC",
            )?
            .query_map([], message_from_row)?
            .collect()
    }

    /// Every sticker kept with the sound it plays, oldest first.
    pub(crate) fn sounding_stickers(&self) -> rusqlite::Result<Vec<Message>> {
        self.connection
            .prepare(
                "SELECT * FROM messages WHERE kind = 'Sticker' AND extra IS NOT NULL
                 AND deleted = 0 ORDER BY sent_at",
            )?
            .query_map([], message_from_row)?
            .collect()
    }
}
