//! The oldest message a chat keeps here, which the phone is asked for
//! those before.

use rusqlite::params_from_iter;
use rusqlite::types::Value;

use natizap_protocol::ChatId;

use super::{MessageStore, message_from_row};
use crate::message::Message;

impl MessageStore {
    /// The oldest message filed under any of `chats`, if it keeps one.
    pub(crate) fn oldest(&self, chats: &[ChatId]) -> rusqlite::Result<Option<Message>> {
        let placeholders = vec!["?"; chats.len()].join(", ");
        let mut statement = self.connection.prepare(&format!(
            "SELECT * FROM messages WHERE chat IN ({placeholders})
             ORDER BY sent_at, turn, rowid LIMIT 1"
        ))?;
        let mut rows = statement.query_map(
            params_from_iter(
                chats
                    .iter()
                    .map(|chat| Value::from(chat.as_str().to_owned())),
            ),
            message_from_row,
        )?;
        rows.next().transpose()
    }
}

#[cfg(test)]
mod tests {
    use natizap_protocol::ChatId;

    use crate::message::MessageChange;
    use crate::store::MessageStore;
    use crate::testing::text_message;

    #[test]
    fn finds_the_oldest_message_under_any_address() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        let mut by_lid = text_message("by-lid", 5, false, "first");
        by_lid.chat = ChatId::new("9@lid");
        store.apply(&[
            MessageChange::Received(text_message("later", 20, false, "hi")),
            MessageChange::Received(by_lid),
        ])?;

        let pn = ChatId::new("1@s.whatsapp.net");
        let both = [pn.clone(), ChatId::new("9@lid")];
        assert_eq!(
            store.oldest(&both)?.map(|message| message.id),
            Some("by-lid".into())
        );
        assert_eq!(
            store.oldest(&[pn])?.map(|message| message.id),
            Some("later".into())
        );
        assert!(store.oldest(&[ChatId::new("2@s.whatsapp.net")])?.is_none());
        Ok(())
    }
}
