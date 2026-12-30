//! Photos and videos sent more than once, kept as one message.

use natizap_protocol::{ChatId, Media};
use rusqlite::{Transaction, params};

use super::{forget, insert};
use crate::message::Message;

/// Takes `copy`, another copy of what message `original` of its chat
/// brought: `better`, its file takes the place of that message's. A copy
/// filed as a message of its own before this was understood goes. When the
/// message it is a copy of is not here, it is filed as one of its own.
pub(super) fn file(
    tx: &Transaction<'_>,
    original: &str,
    better: bool,
    copy: &Message,
) -> rusqlite::Result<()> {
    let known = tx
        .prepare_cached("SELECT 1 FROM messages WHERE chat = ?1 AND id = ?2")?
        .exists(params![copy.chat.as_str(), original])?;
    if !known {
        return insert(tx, copy);
    }
    if let Some(media) = copy.media.as_ref().filter(|_| better) {
        replace(tx, &copy.chat, original, media)?;
    }
    forget::remove(tx, &copy.chat, &copy.id)
}

/// Puts `media` in the place of what message `id` holds, to be downloaded
/// anew. One deleted for everyone, or already holding it, stays as it is.
fn replace(tx: &Transaction<'_>, chat: &ChatId, id: &str, media: &Media) -> rusqlite::Result<()> {
    let thumbnail = media.hd_thumbnail.as_ref();
    tx.prepare_cached(
        "UPDATE messages SET media_copy_id = ?3, media_file = NULL,
             media_mime = ?4, media_size = ?5,
             media_width = coalesce(?6, media_width),
             media_height = coalesce(?7, media_height),
             media_seconds = coalesce(?8, media_seconds),
             media_thumbnail = coalesce(?9, media_thumbnail),
             media_direct_path = ?10, media_key = ?11,
             media_sha256 = ?12, media_enc_sha256 = ?13,
             media_hd_thumbnail_path = ?14, media_hd_thumbnail_sha256 = ?15,
             media_hd_thumbnail_enc_sha256 = ?16
         WHERE chat = ?1 AND id = ?2 AND deleted = 0 AND media_copy_id IS NOT ?3",
    )?
    .execute(params![
        chat.as_str(),
        id,
        media.copy_id,
        media.mime,
        media.size.and_then(|size| i64::try_from(size).ok()),
        media.width,
        media.height,
        media.seconds,
        media.thumbnail,
        media.direct_path,
        media.media_key,
        media.file_sha256,
        media.file_enc_sha256,
        thumbnail.map(|thumbnail| &thumbnail.direct_path),
        thumbnail.map(|thumbnail| &thumbnail.sha256),
        thumbnail.map(|thumbnail| &thumbnail.enc_sha256),
    ])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use natizap_protocol::ContentKind;

    use super::super::MessageStore;
    use super::super::tests::{ids, message};
    use super::*;
    use crate::message::MessageChange;

    fn photo(id: &str, path: &str, copy_id: Option<&str>) -> Message {
        Message {
            kind: ContentKind::Photo,
            media: Some(Media {
                direct_path: path.into(),
                copy_id: copy_id.map(Into::into),
                ..Media::default()
            }),
            ..message("1@lid", id, 10, "caption")
        }
    }

    fn copied(better: bool) -> MessageChange {
        MessageChange::Copied {
            original: "first".into(),
            better,
            copy: photo("second", "/large", Some("second")),
        }
    }

    fn saved(file: &str, copy_id: Option<&str>) -> MessageChange {
        MessageChange::MediaSaved {
            message_id: "first".into(),
            copy_id: copy_id.map(Into::into),
            file: file.into(),
            direct_path: None,
        }
    }

    fn kept(store: &MessageStore) -> rusqlite::Result<Vec<Message>> {
        store.latest(&[ChatId::new("1@lid")], 10)
    }

    #[test]
    fn a_better_copy_takes_the_place_of_the_first() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        store.apply(&[
            MessageChange::Received(photo("first", "/small", None)),
            saved("/media/small.jpg", None),
            copied(true),
        ])?;
        let messages = kept(&store)?;
        assert_eq!(ids(&messages), ["first"]);
        let media = messages[0].media.as_ref();
        assert_eq!(
            media.map(|media| media.direct_path.as_str()),
            Some("/large")
        );
        assert_eq!(messages[0].media_file, None);
        Ok(())
    }

    #[test]
    fn the_first_copy_landing_late_does_not_pass_for_the_better_one() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        store.apply(&[
            MessageChange::Received(photo("first", "/small", None)),
            copied(true),
            saved("/media/small.jpg", None),
        ])?;
        assert_eq!(kept(&store)?[0].media_file, None);
        store.apply(&[saved("/media/large.jpg", Some("second"))])?;
        // Told of the copy again, as by the history, it keeps the file.
        store.apply(&[copied(true)])?;
        assert_eq!(
            kept(&store)?[0].media_file,
            Some(PathBuf::from("/media/large.jpg"))
        );
        Ok(())
    }

    #[test]
    fn a_copy_that_is_not_better_changes_nothing() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        store.apply(&[
            MessageChange::Received(photo("first", "/small", None)),
            copied(false),
        ])?;
        let messages = kept(&store)?;
        assert_eq!(ids(&messages), ["first"]);
        assert_eq!(
            messages[0].media.as_ref().map(|m| m.direct_path.as_str()),
            Some("/small")
        );
        Ok(())
    }

    #[test]
    fn a_copy_whose_first_never_came_shows_on_its_own() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        store.apply(&[copied(true)])?;
        assert_eq!(ids(&kept(&store)?), ["second"]);
        // The first comes after all, and the copy again with the history.
        store.apply(&[
            MessageChange::Received(photo("first", "/small", None)),
            copied(true),
        ])?;
        assert_eq!(ids(&kept(&store)?), ["first"]);
        Ok(())
    }
}
