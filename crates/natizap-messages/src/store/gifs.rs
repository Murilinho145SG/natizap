//! The GIFs sent and received in every chat, and the ones kept among
//! favorites on this computer.

use std::collections::HashSet;

use rusqlite::params;

use super::{MessageStore, message_from_row};
use crate::message::Message;

/// The most GIFs the tray lists: more would never be scrolled to.
const MOST_GIFS: usize = 300;

impl MessageStore {
    /// Every GIF in every chat, newest first, each file once: the same GIF
    /// forwarded around shows once, as its newest copy.
    pub(crate) fn gifs(&self) -> rusqlite::Result<Vec<Message>> {
        let messages: Vec<Message> = self
            .connection
            .prepare_cached(
                "SELECT * FROM messages WHERE media_gif = 1 AND deleted = 0
                 AND view_once IS NULL ORDER BY sent_at DESC",
            )?
            .query_map([], message_from_row)?
            .collect::<rusqlite::Result<_>>()?;
        let mut seen = HashSet::new();
        Ok(messages
            .into_iter()
            .filter(|message| {
                message
                    .media
                    .as_ref()
                    .is_some_and(|media| seen.insert(media.file_sha256.clone()))
            })
            .take(MOST_GIFS)
            .collect())
    }

    /// The ids of the messages whose GIFs are favorites, the newest kept
    /// first.
    pub(crate) fn gif_favorites(&self) -> rusqlite::Result<Vec<String>> {
        self.connection
            .prepare_cached("SELECT message_id FROM gif_favorites ORDER BY at DESC")?
            .query_map([], |row| row.get(0))?
            .collect()
    }

    /// Keeps the GIF of message `message_id` among favorites since `at`, in
    /// Unix seconds, or takes it out.
    pub(crate) fn set_gif_favorite(
        &self,
        message_id: &str,
        favorite: bool,
        at: i64,
    ) -> rusqlite::Result<()> {
        if favorite {
            self.connection
                .prepare_cached(
                    "INSERT INTO gif_favorites (message_id, at) VALUES (?1, ?2)
                     ON CONFLICT (message_id) DO UPDATE SET at = excluded.at",
                )?
                .execute(params![message_id, at])?;
        } else {
            self.connection
                .prepare_cached("DELETE FROM gif_favorites WHERE message_id = ?1")?
                .execute(params![message_id])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use natizap_protocol::{ChatId, ContentKind, Media};

    use crate::message::MessageChange;
    use crate::store::MessageStore;
    use crate::testing::text_message;

    fn gif(chat: &str, id: &str, sent_at: i64, sha: u8) -> crate::message::Message {
        let mut gif = text_message(id, sent_at, false, "");
        gif.chat = ChatId::new(chat);
        gif.text = None;
        gif.kind = ContentKind::Video;
        gif.media = Some(Media {
            gif: true,
            direct_path: format!("/v/{id}"),
            file_sha256: vec![sha],
            ..Media::default()
        });
        gif
    }

    #[test]
    fn lists_each_gif_once_newest_first() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        let mut video = gif("a@s.whatsapp.net", "v", 50, 9);
        if let Some(media) = video.media.as_mut() {
            media.gif = false;
        }
        store.apply(&[
            MessageChange::Received(gif("a@s.whatsapp.net", "old", 10, 1)),
            MessageChange::Received(gif("b@s.whatsapp.net", "forwarded", 30, 1)),
            MessageChange::Received(gif("a@s.whatsapp.net", "other", 20, 2)),
            MessageChange::Received(video),
        ])?;
        let ids: Vec<String> = store.gifs()?.into_iter().map(|gif| gif.id).collect();
        assert_eq!(ids, ["forwarded", "other"]);
        assert_eq!(
            store.gifs()?[0].chat,
            ChatId::new("b@s.whatsapp.net"),
            "the newest copy is kept"
        );
        Ok(())
    }

    #[test]
    fn keeps_favorites_newest_first() -> rusqlite::Result<()> {
        let store = MessageStore::in_memory()?;
        store.set_gif_favorite("a", true, 10)?;
        store.set_gif_favorite("b", true, 20)?;
        store.set_gif_favorite("a", true, 30)?;
        assert_eq!(store.gif_favorites()?, ["a", "b"]);
        store.set_gif_favorite("a", false, 40)?;
        assert_eq!(store.gif_favorites()?, ["b"]);
        Ok(())
    }
}
