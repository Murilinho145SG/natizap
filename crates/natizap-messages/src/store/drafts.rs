//! What was written in each chat and not sent yet, kept across launches.

use rusqlite::params;

use super::MessageStore;

impl MessageStore {
    /// Keeps `text` as `chat`'s draft, or forgets its draft when `None`.
    pub(crate) fn keep_draft(&self, chat: &str, text: Option<&str>) -> rusqlite::Result<()> {
        match text {
            Some(text) => self
                .connection
                .prepare_cached("INSERT OR REPLACE INTO drafts (chat, text) VALUES (?1, ?2)")?
                .execute(params![chat, text]),
            None => self
                .connection
                .prepare_cached("DELETE FROM drafts WHERE chat = ?1")?
                .execute(params![chat]),
        }
        .map(drop)
    }

    /// Every draft kept, as `(chat, text)`.
    pub(crate) fn drafts(&self) -> rusqlite::Result<Vec<(String, String)>> {
        self.connection
            .prepare_cached("SELECT chat, text FROM drafts")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_draft_until_it_is_forgotten() -> rusqlite::Result<()> {
        let store = MessageStore::in_memory()?;
        store.keep_draft("a@s.whatsapp.net", Some("see you"))?;
        store.keep_draft("a@s.whatsapp.net", Some("see you at 8"))?;
        store.keep_draft("b@g.us", Some("ok"))?;
        store.keep_draft("b@g.us", None)?;
        assert_eq!(
            store.drafts()?,
            [("a@s.whatsapp.net".to_owned(), "see you at 8".to_owned())]
        );
        Ok(())
    }
}
