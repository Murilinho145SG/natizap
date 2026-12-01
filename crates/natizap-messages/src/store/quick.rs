//! Quick replies: texts the user saved under a short word, typed after a
//! slash in the composer.

use rusqlite::params;

use super::MessageStore;

/// A text saved under a short word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct QuickReply {
    /// What follows the slash, as `pix` for `/pix`.
    pub(crate) word: String,
    pub(crate) text: String,
}

impl MessageStore {
    /// Keeps `text` under `word`, or forgets `word` when `None`.
    pub(crate) fn keep_quick_reply(&self, word: &str, text: Option<&str>) -> rusqlite::Result<()> {
        match text {
            Some(text) => self
                .connection
                .prepare_cached(
                    "INSERT OR REPLACE INTO quick_replies (word, text) VALUES (?1, ?2)",
                )?
                .execute(params![word, text]),
            None => self
                .connection
                .prepare_cached("DELETE FROM quick_replies WHERE word = ?1")?
                .execute(params![word]),
        }
        .map(drop)
    }

    /// Every quick reply, by word.
    pub(crate) fn quick_replies(&self) -> rusqlite::Result<Vec<QuickReply>> {
        self.connection
            .prepare_cached("SELECT word, text FROM quick_replies ORDER BY word")?
            .query_map([], |row| {
                Ok(QuickReply {
                    word: row.get(0)?,
                    text: row.get(1)?,
                })
            })?
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_quick_replies_by_word() -> rusqlite::Result<()> {
        let store = MessageStore::in_memory()?;
        store.keep_quick_reply("pix", Some("my key"))?;
        store.keep_quick_reply("addr", Some("Rua A, 1"))?;
        store.keep_quick_reply("pix", Some("my new key"))?;
        store.keep_quick_reply("addr", None)?;
        assert_eq!(
            store.quick_replies()?,
            [QuickReply {
                word: "pix".into(),
                text: "my new key".into()
            }]
        );
        Ok(())
    }
}
