//! What voice notes say, as the speech model heard them, kept so each is
//! transcribed once.

use rusqlite::params;

use super::MessageStore;

impl MessageStore {
    /// Keeps `text` as what voice note `message_id` says.
    pub(crate) fn keep_transcript(&self, message_id: &str, text: &str) -> rusqlite::Result<()> {
        self.connection
            .prepare_cached(
                "INSERT OR REPLACE INTO transcripts (message_id, text) VALUES (?1, ?2)",
            )?
            .execute(params![message_id, text])
            .map(drop)
    }

    /// Every transcript kept, as `(message_id, text)`.
    pub(crate) fn transcripts(&self) -> rusqlite::Result<Vec<(String, String)>> {
        self.connection
            .prepare_cached("SELECT message_id, text FROM transcripts")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_a_voice_note_says() -> rusqlite::Result<()> {
        let store = MessageStore::in_memory()?;
        store.keep_transcript("v1", "see you at eight")?;
        store.keep_transcript("v1", "see you at nine")?;
        assert_eq!(
            store.transcripts()?,
            [("v1".to_owned(), "see you at nine".to_owned())]
        );
        Ok(())
    }
}
