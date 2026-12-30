//! Keeping what a message said before it was edited or deleted for
//! everyone, when the user asked to.

use natizap_protocol::ChatId;
use rusqlite::{Transaction, params};

use super::MessageStore;

/// What stays readable after its sender changes their mind. Nothing, until
/// the user asks for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Keeping {
    /// Messages deleted for everyone.
    pub(crate) deleted: bool,
    /// What edited messages said before.
    pub(crate) edits: bool,
}

/// What a message said before an edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Version {
    pub(crate) text: String,
    /// When it was sent or edited to say that, in Unix seconds.
    pub(crate) written_at: i64,
}

impl MessageStore {
    /// Keeps what `keeping` says from now on; what was kept before stays.
    pub(crate) fn keep(&mut self, keeping: Keeping) {
        self.keeping = keeping;
    }

    /// What message `id` said before each of its edits, oldest first.
    pub(crate) fn versions(&self, chats: &[ChatId], id: &str) -> rusqlite::Result<Vec<Version>> {
        let mut versions = Vec::new();
        let mut reading = self.connection.prepare_cached(
            "SELECT text, written_at FROM versions WHERE chat = ?1 AND id = ?2 ORDER BY rowid",
        )?;
        for chat in chats {
            let read = reading.query_map(params![chat.as_str(), id], |row| {
                Ok(Version {
                    text: row.get(0)?,
                    written_at: row.get(1)?,
                })
            })?;
            for version in read {
                versions.push(version?);
            }
        }
        Ok(versions)
    }
}

/// Has message `id` say `text` since `at`, first keeping what it said when
/// `keeping` asks for it.
pub(super) fn edit(
    tx: &Transaction<'_>,
    keeping: Keeping,
    chat: &ChatId,
    id: &str,
    text: Option<&str>,
    at: i64,
) -> rusqlite::Result<()> {
    if keeping.edits {
        // An edit can come twice; the second changes nothing.
        tx.prepare_cached(
            "INSERT INTO versions (chat, id, text, written_at)
             SELECT chat, id, text, coalesce(edited_at, sent_at) FROM messages
             WHERE chat = ?1 AND id = ?2 AND text IS NOT NULL AND text IS NOT ?3",
        )?
        .execute(params![chat.as_str(), id, text])?;
    }
    tx.prepare_cached(
        "UPDATE messages SET text = ?3, edited = 1, edited_at = ?4,
             versions = (SELECT count(*) FROM versions WHERE chat = ?1 AND id = ?2)
         WHERE chat = ?1 AND id = ?2",
    )?
    .execute(params![chat.as_str(), id, text, at])?;
    Ok(())
}

/// Takes back message `id`, deleted for everyone: only marks it when
/// `keeping` asks to keep it, else forgets what it said. This account's own
/// go, for whoever deleted them meant it, and so do those that open once
/// and status updates, which are not chat messages.
pub(super) fn revoke(
    tx: &Transaction<'_>,
    keeping: Keeping,
    chat: &ChatId,
    id: &str,
) -> rusqlite::Result<()> {
    if keeping.deleted {
        let kept = tx
            .prepare_cached(
                "UPDATE messages SET revoked = 1
                 WHERE chat = ?1 AND id = ?2 AND from_me = 0 AND deleted = 0
                     AND view_once IS NULL AND chat <> 'status@broadcast'",
            )?
            .execute(params![chat.as_str(), id])?;
        if kept > 0 {
            return Ok(());
        }
    }
    // One kept already stays, if its deletion comes again after the
    // setting was turned off.
    tx.prepare_cached(
        "UPDATE messages SET text = NULL, deleted = 1, versions = 0
         WHERE chat = ?1 AND id = ?2 AND revoked = 0",
    )?
    .execute(params![chat.as_str(), id])?;
    tx.prepare_cached(
        "DELETE FROM versions WHERE chat = ?1 AND id = ?2 AND EXISTS (
             SELECT 1 FROM messages WHERE chat = ?1 AND id = ?2 AND deleted = 1)",
    )?
    .execute(params![chat.as_str(), id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use natizap_protocol::ChatId;

    use super::{Keeping, Version};
    use crate::message::{Message, MessageChange};
    use crate::store::MessageStore;
    use crate::testing::text_message;

    const EVERYTHING: Keeping = Keeping {
        deleted: true,
        edits: true,
    };

    fn chat() -> ChatId {
        ChatId::new("1@s.whatsapp.net")
    }

    fn edited(id: &str, text: &str, at: i64) -> MessageChange {
        MessageChange::Edited {
            chat: chat(),
            id: id.into(),
            text: Some(text.into()),
            at,
        }
    }

    fn deleted(id: &str) -> MessageChange {
        MessageChange::Deleted {
            chat: chat(),
            id: id.into(),
        }
    }

    fn read(store: &MessageStore) -> rusqlite::Result<Vec<Message>> {
        store.latest(&[chat()], 10)
    }

    #[test]
    fn a_deleted_message_keeps_its_words_only_when_asked() -> rusqlite::Result<()> {
        for (keeping, text) in [(EVERYTHING, Some("oi")), (Keeping::default(), None)] {
            let mut store = MessageStore::in_memory()?;
            store.keep(keeping);
            store.apply(&[
                MessageChange::Received(text_message("a", 10, false, "oi")),
                deleted("a"),
            ])?;
            let message = &read(&store)?[0];
            assert_eq!(message.text.as_deref(), text);
            assert_eq!(message.kept.revoked, keeping.deleted);
            assert_eq!(message.deleted, !keeping.deleted);
        }
        Ok(())
    }

    #[test]
    fn what_this_account_deletes_goes_even_so() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        store.keep(EVERYTHING);
        store.apply(&[
            MessageChange::Received(text_message("a", 10, true, "arrependi")),
            deleted("a"),
        ])?;
        assert!(read(&store)?[0].deleted);
        assert_eq!(read(&store)?[0].text, None);
        Ok(())
    }

    #[test]
    fn an_edited_message_keeps_what_it_said_and_when() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        store.keep(EVERYTHING);
        store.apply(&[
            MessageChange::Received(text_message("a", 10, false, "um")),
            edited("a", "dois", 20),
            // The same edit again, as a resent history brings it.
            edited("a", "dois", 20),
            edited("a", "três", 30),
        ])?;
        let version = |text: &str, written_at| Version {
            text: text.into(),
            written_at,
        };
        assert_eq!(
            store.versions(&[chat()], "a")?,
            [version("um", 10), version("dois", 20)]
        );
        let message = &read(&store)?[0];
        assert_eq!(message.text.as_deref(), Some("três"));
        assert!(message.edited && message.kept.versions);
        Ok(())
    }

    #[test]
    fn removing_a_message_or_its_chat_takes_its_versions() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        store.keep(EVERYTHING);
        let removing = [
            MessageChange::Removed {
                chat: chat(),
                id: "a".into(),
            },
            MessageChange::Forgotten {
                chat: chat(),
                keep_starred: true,
            },
        ];
        for removal in removing {
            store.apply(&[
                MessageChange::Received(text_message("a", 10, false, "um")),
                edited("a", "dois", 20),
            ])?;
            assert_eq!(store.versions(&[chat()], "a")?.len(), 1);
            store.apply(&[removal])?;
            assert_eq!(store.versions(&[chat()], "a")?, []);
        }
        Ok(())
    }

    #[test]
    fn nothing_is_kept_of_an_edit_unless_asked() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        store.apply(&[
            MessageChange::Received(text_message("a", 10, false, "um")),
            edited("a", "dois", 20),
        ])?;
        assert_eq!(store.versions(&[chat()], "a")?, []);
        assert!(!read(&store)?[0].kept.versions);
        Ok(())
    }
}
