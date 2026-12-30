//! Who got and who read each message this account sent, and when: what a
//! message's info shows.

use natizap_protocol::ChatId;
use rusqlite::{Transaction, params};

use super::MessageStore;
use crate::message::Delivery;

/// What one person's phone said about a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Receipt {
    pub(crate) reader: ChatId,
    /// When it reached their phone, in Unix seconds.
    pub(crate) delivered_at: Option<i64>,
    /// When they read or played it.
    pub(crate) read_at: Option<i64>,
}

/// Keeps that `by` got (`delivery` delivered) or read the messages `ids`
/// at `at`. The first time of each kind stays: receipts can come again.
pub(super) fn keep(
    tx: &Transaction<'_>,
    ids: &[String],
    by: &ChatId,
    delivery: Delivery,
    at: i64,
) -> rusqlite::Result<()> {
    if by.as_str().is_empty() {
        return Ok(());
    }
    // Reading implies the message arrived, even with that receipt lost.
    let (delivered, read) = match delivery {
        Delivery::Read => (Some(at), Some(at)),
        _ => (Some(at), None),
    };
    let mut keep = tx.prepare_cached(
        "INSERT INTO receipts (message_id, reader, delivered_at, read_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (message_id, reader) DO UPDATE SET
            delivered_at = COALESCE(receipts.delivered_at, excluded.delivered_at),
            read_at = COALESCE(receipts.read_at, excluded.read_at)",
    )?;
    for id in ids {
        keep.execute(params![id, by.as_str(), delivered, read])?;
    }
    Ok(())
}

/// Moves message `id` of `chat`, just filed, to where the receipts already
/// kept say it is. Receipts for a message sent from the phone can come
/// before the message itself does, and found nothing to move then.
///
/// Anyone's reading counts. An arrival counts only in a chat with whoever
/// it arrived to: this account's own devices say so too, which is no sign
/// that anyone else got it.
pub(super) fn catch_up(tx: &Transaction<'_>, chat: &ChatId, id: &str) -> rusqlite::Result<()> {
    tx.prepare_cached(
        "UPDATE messages SET delivery = CASE
             WHEN EXISTS (SELECT 1 FROM receipts
                          WHERE message_id = messages.id AND read_at IS NOT NULL)
             THEN 'read' ELSE 'delivered' END
         WHERE chat = ?1 AND id = ?2 AND from_me = 1 AND delivery IN ('sent', 'delivered')
           AND EXISTS (SELECT 1 FROM receipts WHERE message_id = messages.id
                       AND (read_at IS NOT NULL OR reader = messages.chat))",
    )?
    .execute(params![chat.as_str(), id])?;
    Ok(())
}

impl MessageStore {
    /// What each person's phone said about message `id`, those who read
    /// it first, earliest first.
    pub(crate) fn receipts(&self, id: &str) -> rusqlite::Result<Vec<Receipt>> {
        self.connection
            .prepare_cached(
                "SELECT reader, delivered_at, read_at FROM receipts WHERE message_id = ?1
                 ORDER BY read_at IS NULL, read_at, delivered_at",
            )?
            .query_map(params![id], |row| {
                Ok(Receipt {
                    reader: ChatId::new(&row.get::<_, String>(0)?),
                    delivered_at: row.get(1)?,
                    read_at: row.get(2)?,
                })
            })?
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::super::schema::MIGRATIONS;
    use super::super::search;
    use super::super::tests::message;
    use crate::message::{Message, MessageChange};

    use super::*;

    fn receipt(id: &str, by: &str, delivery: Delivery, at: i64) -> MessageChange {
        MessageChange::Progressed {
            ids: vec![id.into()],
            delivery,
            by: ChatId::new(by),
            at,
        }
    }

    #[test]
    fn keeps_when_each_person_got_and_read_a_message() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        store.apply(&[
            receipt("m", "ana@lid", Delivery::Delivered, 10),
            receipt("m", "bia@lid", Delivery::Delivered, 11),
            receipt("m", "ana@lid", Delivery::Read, 20),
            // A late repeat changes nothing.
            receipt("m", "ana@lid", Delivery::Delivered, 30),
        ])?;
        let seen: Vec<(String, Option<i64>, Option<i64>)> = store
            .receipts("m")?
            .into_iter()
            .map(|r| (r.reader.as_str().to_owned(), r.delivered_at, r.read_at))
            .collect();
        assert_eq!(
            seen,
            [
                ("ana@lid".to_owned(), Some(10), Some(20)),
                ("bia@lid".to_owned(), Some(11), None)
            ]
        );
        Ok(())
    }

    /// Where the only message of `chat` is said to be.
    fn delivery(store: &MessageStore, chat: &str) -> rusqlite::Result<Delivery> {
        Ok(store.latest(&[ChatId::new(chat)], 1)?[0].delivery)
    }

    fn sent(chat: &str, id: &str) -> Message {
        Message {
            from_me: true,
            ..message(chat, id, 10, "hi")
        }
    }

    #[test]
    fn a_receipt_that_comes_before_its_message_reaches_it() -> rusqlite::Result<()> {
        for said in [Delivery::Delivered, Delivery::Read] {
            let mut store = MessageStore::in_memory()?;
            store.apply(&[receipt("m", "ana@lid", said, 20)])?;
            store.apply(&[MessageChange::Received(sent("ana@lid", "m"))])?;
            assert_eq!(delivery(&store, "ana@lid")?, said);
        }
        Ok(())
    }

    #[test]
    fn a_receipt_that_comes_before_whatsapp_names_the_message_reaches_it() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        let mut sending = sent("ana@lid", "local-1");
        sending.delivery = Delivery::Sending;
        store.apply(&[
            MessageChange::Sending(sending),
            receipt("m", "ana@lid", Delivery::Read, 20),
            MessageChange::Accepted {
                chat: ChatId::new("ana@lid"),
                local_id: "local-1".into(),
                id: "m".into(),
                media: None,
                sound: None,
                secret: None,
            },
        ])?;
        assert_eq!(delivery(&store, "ana@lid")?, Delivery::Read);
        Ok(())
    }

    #[test]
    fn this_accounts_own_devices_do_not_count_as_an_arrival() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        store.apply(&[receipt("m", "me@lid", Delivery::Delivered, 20)])?;
        store.apply(&[MessageChange::Received(sent("ana@lid", "m"))])?;
        assert_eq!(delivery(&store, "ana@lid")?, Delivery::Sent);
        Ok(())
    }

    #[test]
    fn messages_filed_before_early_receipts_counted_are_repaired() -> rusqlite::Result<()> {
        let connection = Connection::open_in_memory()?;
        search::define_functions(&connection)?;
        // The store as it was just before the repair.
        let repair = MIGRATIONS
            .iter()
            .position(|migration| migration.contains("SET delivery = 'read'"))
            .unwrap_or(MIGRATIONS.len());
        for migration in &MIGRATIONS[..repair] {
            connection.execute_batch(migration)?;
        }
        connection.execute_batch(&format!(
            "PRAGMA user_version = {repair};
             INSERT INTO messages (chat, id, from_me, sent_at, kind, edited, deleted, delivery)
             VALUES ('ana@lid', 'read', 1, 10, 'Message', 0, 0, 'sent'),
                    ('bia@lid', 'arrived', 1, 10, 'Message', 0, 0, 'sent'),
                    ('caio@lid', 'mine', 1, 10, 'Message', 0, 0, 'sent'),
                    ('duda@lid', 'failed', 1, 10, 'Message', 0, 0, 'failed');
             INSERT INTO receipts (message_id, reader, delivered_at, read_at)
             VALUES ('read', 'ana@lid', 11, 12), ('arrived', 'bia@lid', 11, NULL),
                    ('mine', 'me@lid', 11, NULL), ('failed', 'duda@lid', 11, 12);"
        ))?;
        let store = MessageStore::init(connection)?;
        assert_eq!(delivery(&store, "ana@lid")?, Delivery::Read);
        assert_eq!(delivery(&store, "bia@lid")?, Delivery::Delivered);
        assert_eq!(delivery(&store, "caio@lid")?, Delivery::Sent);
        assert_eq!(delivery(&store, "duda@lid")?, Delivery::Failed);
        Ok(())
    }
}
