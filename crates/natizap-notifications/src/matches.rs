//! Which messages held an alert word, kept so they can be listed once
//! their notifications are gone. Only where each message is: what it says
//! stays with the messages, so one deleted there leaves nothing here.

use std::path::Path;

use natizap_protocol::ChatId;
use rusqlite::{Connection, params};

/// How many are kept; the oldest go first.
const KEPT: usize = 200;

/// Schema history: `MIGRATIONS[n]` upgrades the store from version `n` to
/// `n + 1`; stores are migrated, never rebuilt.
const MIGRATIONS: &[&str] = &["CREATE TABLE matches (
        chat TEXT NOT NULL,
        id TEXT NOT NULL,
        word TEXT NOT NULL,
        sent_at INTEGER NOT NULL,
        PRIMARY KEY (chat, id)
    );"];

/// A message that held an alert word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertMatch {
    /// An address of its chat.
    pub chat: ChatId,
    /// WhatsApp's id for it.
    pub id: String,
    /// The word, as the user wrote it.
    pub(crate) word: String,
    /// When it was sent, in Unix seconds.
    pub(crate) sent_at: i64,
}

/// The matches on disk.
#[derive(Debug)]
pub(crate) struct MatchStore {
    connection: Connection,
}

impl MatchStore {
    /// Opens the store at `path`, creating it if needed.
    pub(crate) fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    fn init(connection: Connection) -> rusqlite::Result<Self> {
        let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let applied = usize::try_from(version).unwrap_or(0);
        for (from, migration) in MIGRATIONS.iter().enumerate().skip(applied) {
            connection.execute_batch(&format!(
                "BEGIN; {migration} PRAGMA user_version = {}; COMMIT;",
                from + 1
            ))?;
        }
        Ok(Self { connection })
    }

    /// Those kept, newest first.
    pub(crate) fn load(&self) -> rusqlite::Result<Vec<AlertMatch>> {
        self.connection
            .prepare("SELECT chat, id, word, sent_at FROM matches ORDER BY sent_at DESC")?
            .query_map([], |row| {
                Ok(AlertMatch {
                    chat: ChatId::new(&row.get::<_, String>(0)?),
                    id: row.get(1)?,
                    word: row.get(2)?,
                    sent_at: row.get(3)?,
                })
            })?
            .collect()
    }

    /// Keeps `matches`, letting the oldest go past [`KEPT`]. A message that
    /// comes again changes nothing.
    pub(crate) fn add(&mut self, matches: &[AlertMatch]) -> rusqlite::Result<()> {
        let tx = self.connection.transaction()?;
        for found in matches {
            tx.execute(
                "INSERT OR IGNORE INTO matches (chat, id, word, sent_at) VALUES (?1, ?2, ?3, ?4)",
                params![found.chat.as_str(), found.id, found.word, found.sent_at],
            )?;
        }
        tx.execute(
            &format!(
                "DELETE FROM matches WHERE rowid NOT IN (
                     SELECT rowid FROM matches ORDER BY sent_at DESC LIMIT {KEPT})"
            ),
            [],
        )?;
        tx.commit()
    }
}

/// Puts `new` among `known`, newest first and each message once, as the
/// store keeps them.
pub(crate) fn merge(known: &mut Vec<AlertMatch>, new: Vec<AlertMatch>) {
    for found in new {
        if !known
            .iter()
            .any(|known| known.id == found.id && known.chat == found.chat)
        {
            known.push(found);
        }
    }
    known.sort_by_key(|found| std::cmp::Reverse(found.sent_at));
    known.truncate(KEPT);
}

#[cfg(test)]
mod tests {
    use natizap_protocol::ChatId;
    use rusqlite::Connection;

    use super::{AlertMatch, KEPT, MatchStore, merge};

    fn found(id: &str, sent_at: i64) -> AlertMatch {
        AlertMatch {
            chat: ChatId::new("1@g.us"),
            id: id.into(),
            word: "pix".into(),
            sent_at,
        }
    }

    #[test]
    fn keeps_each_message_once_and_only_the_newest() -> rusqlite::Result<()> {
        let mut store = MatchStore::init(Connection::open_in_memory()?)?;
        let many: Vec<AlertMatch> = (0..)
            .take(KEPT + 5)
            .map(|n| found(&n.to_string(), n))
            .collect();
        store.add(&many)?;
        store.add(&many[KEPT..])?;
        let kept = store.load()?;
        assert_eq!(kept.len(), KEPT);
        assert_eq!(kept.first(), many.last());

        let mut listed = Vec::new();
        merge(&mut listed, many.clone());
        merge(&mut listed, many[KEPT..].to_vec());
        assert_eq!(listed, kept);
        Ok(())
    }
}
