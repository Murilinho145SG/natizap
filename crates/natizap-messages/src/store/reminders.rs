//! Messages the user asked to be reminded of, kept until the reminder
//! rings or is given up.

use natizap_protocol::ChatId;
use rusqlite::params;

use super::MessageStore;

/// A message to be reminded of at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reminder {
    /// The message's id.
    pub(crate) message_id: String,
    /// The chat it is in.
    pub(crate) chat: ChatId,
    /// What the reminder says of it: its text, or what it is.
    pub(crate) summary: String,
    /// When, in Unix seconds.
    pub(crate) at: i64,
}

impl MessageStore {
    /// Keeps `reminder`, in place of any other for the same message.
    pub(crate) fn remind(&self, reminder: &Reminder) -> rusqlite::Result<()> {
        self.connection
            .prepare_cached(
                "INSERT OR REPLACE INTO reminders (message_id, chat, summary, at)
                 VALUES (?1, ?2, ?3, ?4)",
            )?
            .execute(params![
                reminder.message_id,
                reminder.chat.as_str(),
                reminder.summary,
                reminder.at
            ])
            .map(drop)
    }

    /// Forgets the reminder of message `message_id`.
    pub(crate) fn forget_reminder(&self, message_id: &str) -> rusqlite::Result<()> {
        self.connection
            .prepare_cached("DELETE FROM reminders WHERE message_id = ?1")?
            .execute([message_id])
            .map(drop)
    }

    /// Every reminder waiting, soonest first.
    pub(crate) fn all_reminders(&self) -> rusqlite::Result<Vec<Reminder>> {
        self.connection
            .prepare_cached("SELECT message_id, chat, summary, at FROM reminders ORDER BY at")?
            .query_map([], |row| {
                Ok(Reminder {
                    message_id: row.get(0)?,
                    chat: ChatId::new(&row.get::<_, String>(1)?),
                    summary: row.get(2)?,
                    at: row.get(3)?,
                })
            })?
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reminder(id: &str, at: i64) -> Reminder {
        Reminder {
            message_id: id.into(),
            chat: ChatId::new("1@s.whatsapp.net"),
            summary: format!("about {id}"),
            at,
        }
    }

    #[test]
    fn keeps_one_reminder_per_message_soonest_first() -> rusqlite::Result<()> {
        let store = MessageStore::in_memory()?;
        store.remind(&reminder("late", 200))?;
        store.remind(&reminder("soon", 100))?;
        // Asked again: the later time replaces the first.
        store.remind(&reminder("moved", 50))?;
        store.remind(&reminder("moved", 300))?;
        store.remind(&reminder("gone", 150))?;
        store.forget_reminder("gone")?;
        let kept: Vec<(String, i64)> = store
            .all_reminders()?
            .into_iter()
            .map(|reminder| (reminder.message_id, reminder.at))
            .collect();
        assert_eq!(
            kept,
            [
                ("soon".into(), 100),
                ("late".into(), 200),
                ("moved".into(), 300)
            ]
        );
        Ok(())
    }
}
