//! Messages written to go out later, kept until they do.

use natizap_protocol::ChatId;
use rusqlite::params;

use super::MessageStore;

/// A text to send to a chat at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Scheduled {
    pub(crate) id: String,
    pub(crate) chat: ChatId,
    pub(crate) text: String,
    /// When to send it, in Unix seconds.
    pub(crate) at: i64,
}

impl MessageStore {
    /// Keeps `scheduled` until it is sent or given up.
    pub(crate) fn schedule(&self, scheduled: &Scheduled) -> rusqlite::Result<()> {
        self.connection
            .prepare_cached(
                "INSERT OR REPLACE INTO scheduled (id, chat, text, at) VALUES (?1, ?2, ?3, ?4)",
            )?
            .execute(params![
                scheduled.id,
                scheduled.chat.as_str(),
                scheduled.text,
                scheduled.at
            ])
            .map(drop)
    }

    /// Forgets the scheduled message `id`.
    pub(crate) fn unschedule(&self, id: &str) -> rusqlite::Result<()> {
        self.connection
            .prepare_cached("DELETE FROM scheduled WHERE id = ?1")?
            .execute(params![id])
            .map(drop)
    }

    /// Every message waiting to go out, soonest first.
    pub(crate) fn all_scheduled(&self) -> rusqlite::Result<Vec<Scheduled>> {
        self.connection
            .prepare_cached("SELECT id, chat, text, at FROM scheduled ORDER BY at")?
            .query_map([], |row| {
                Ok(Scheduled {
                    id: row.get(0)?,
                    chat: ChatId::new(&row.get::<_, String>(1)?),
                    text: row.get(2)?,
                    at: row.get(3)?,
                })
            })?
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scheduled(id: &str, at: i64) -> Scheduled {
        Scheduled {
            id: id.into(),
            chat: ChatId::new("1@s.whatsapp.net"),
            text: "good morning".into(),
            at,
        }
    }

    #[test]
    fn keeps_scheduled_messages_soonest_first_until_given_up() -> rusqlite::Result<()> {
        let store = MessageStore::in_memory()?;
        store.schedule(&scheduled("late", 200))?;
        store.schedule(&scheduled("soon", 100))?;
        store.schedule(&scheduled("gone", 150))?;
        store.unschedule("gone")?;
        let ids: Vec<String> = store.all_scheduled()?.into_iter().map(|s| s.id).collect();
        assert_eq!(ids, ["soon", "late"]);
        Ok(())
    }
}
