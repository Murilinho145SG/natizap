//! The text read in photos, kept so each photo is read once and found by
//! the words in it.

use std::path::PathBuf;

use rusqlite::params;

use super::MessageStore;
use crate::text_search::folded;

impl MessageStore {
    /// Keeps `text` as what photo `message_id` says; empty when it says
    /// nothing, so it is not read again.
    pub(crate) fn keep_photo_text(&self, message_id: &str, text: &str) -> rusqlite::Result<()> {
        self.connection
            .prepare_cached(
                "INSERT OR REPLACE INTO photo_text (message_id, folded) VALUES (?1, ?2)",
            )?
            .execute(params![message_id, folded(text)])
            .map(drop)
    }

    /// The photos downloaded and not read yet, newest first, as
    /// `(message_id, file)`.
    pub(crate) fn unread_photos(&self) -> rusqlite::Result<Vec<(String, PathBuf)>> {
        self.connection
            .prepare_cached(
                "SELECT id, media_file FROM messages
                 WHERE kind = 'Photo' AND media_file IS NOT NULL AND deleted = 0
                   AND view_once IS NULL
                   AND id NOT IN (SELECT message_id FROM photo_text)
                 ORDER BY sent_at DESC",
            )?
            .query_map([], |row| {
                Ok((row.get(0)?, PathBuf::from(row.get::<_, String>(1)?)))
            })?
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use natizap_protocol::ContentKind;

    use super::*;
    use crate::message::MessageChange;
    use crate::testing::text_message;
    use crate::text_search::{Case, Kind};

    #[test]
    fn reads_each_photo_once_and_finds_it_by_its_words() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        let photo = |id: &str, at: i64| {
            let mut photo = text_message(id, at, false, "");
            photo.text = None;
            photo.kind = ContentKind::Photo;
            photo.media_file = Some(PathBuf::from(format!("/media/{id}.jpg")));
            MessageChange::Received(photo)
        };
        store.apply(&[
            photo("p1", 10),
            photo("p2", 20),
            MessageChange::Received(text_message("t", 30, false, "the receipt")),
        ])?;
        assert_eq!(
            store.unread_photos()?,
            [
                ("p2".to_owned(), PathBuf::from("/media/p2.jpg")),
                ("p1".to_owned(), PathBuf::from("/media/p1.jpg")),
            ]
        );
        store.keep_photo_text("p1", "RECEIPT\nTotal 42")?;
        store.keep_photo_text("p2", "")?;
        assert_eq!(store.unread_photos()?, []);
        let found = store.search(None, "recéipt", Case::Insensitive, Kind::Any, 10)?;
        let ids: Vec<&str> = found.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["p1"]);
        let found = store.search(None, "receipt", Case::Insensitive, Kind::Any, 10)?;
        let ids: Vec<&str> = found.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["t", "p1"]);
        Ok(())
    }
}
