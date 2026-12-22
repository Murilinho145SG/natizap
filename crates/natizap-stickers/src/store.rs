//! The favorite stickers, kept on disk so they show before the connection
//! is up, and offline.

use std::path::Path;

use natizap_protocol::{Media, Sticker};
use rusqlite::{Connection, Row, params};

/// Schema history: `MIGRATIONS[n]` upgrades the store from version `n` to
/// `n + 1`; stores are migrated, never rebuilt.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE favorites (
        hash TEXT PRIMARY KEY,
        position INTEGER NOT NULL,
        mime TEXT,
        width INTEGER,
        height INTEGER,
        size INTEGER,
        direct_path TEXT NOT NULL,
        media_key BLOB NOT NULL,
        file_sha256 BLOB NOT NULL,
        file_enc_sha256 BLOB NOT NULL,
        lottie INTEGER NOT NULL
    );",
    // The sounds favorites play, apart from them: WhatsApp's list, which
    // replaces the favorites, does not say them.
    "CREATE TABLE sounds (
        hash TEXT PRIMARY KEY,
        sound_mime TEXT,
        sound_size INTEGER,
        sound_seconds INTEGER,
        sound_direct_path TEXT NOT NULL,
        sound_media_key BLOB NOT NULL,
        sound_sha256 BLOB NOT NULL,
        sound_enc_sha256 BLOB NOT NULL
    );",
];

/// The favorites on disk.
#[derive(Debug)]
pub(crate) struct StickerStore {
    connection: Connection,
}

impl StickerStore {
    /// Opens the store at `path`, creating it if needed.
    pub(crate) fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    fn in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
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

    /// The favorites, in order.
    pub(crate) fn load(&self) -> rusqlite::Result<Vec<Sticker>> {
        self.connection
            .prepare("SELECT * FROM favorites LEFT JOIN sounds USING (hash) ORDER BY position")?
            .query_map([], sticker_from_row)?
            .collect()
    }

    /// Replaces the favorites with `stickers`, in their order. One that
    /// comes without its sound keeps the sound known here.
    pub(crate) fn save(&mut self, stickers: &[Sticker]) -> rusqlite::Result<()> {
        let tx = self.connection.transaction()?;
        tx.execute("DELETE FROM favorites", [])?;
        for (position, sticker) in stickers.iter().enumerate() {
            let media = &sticker.media;
            tx.execute(
                "INSERT OR REPLACE INTO favorites (hash, position, mime, width, height, size,
                     direct_path, media_key, file_sha256, file_enc_sha256, lottie)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    sticker.hash,
                    i64::try_from(position).unwrap_or(i64::MAX),
                    media.mime,
                    media.width,
                    media.height,
                    media.size.and_then(|size| i64::try_from(size).ok()),
                    media.direct_path,
                    media.media_key,
                    media.file_sha256,
                    media.file_enc_sha256,
                    sticker.lottie,
                ],
            )?;
            if let Some(sound) = &sticker.sound {
                tx.execute(
                    "INSERT OR REPLACE INTO sounds VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        sticker.hash,
                        sound.mime,
                        sound.size.and_then(|size| i64::try_from(size).ok()),
                        sound.seconds,
                        sound.direct_path,
                        sound.media_key,
                        sound.file_sha256,
                        sound.file_enc_sha256,
                    ],
                )?;
            }
        }
        tx.execute(
            "DELETE FROM sounds WHERE hash NOT IN (SELECT hash FROM favorites)",
            [],
        )?;
        tx.commit()
    }
}

fn sticker_from_row(row: &Row<'_>) -> rusqlite::Result<Sticker> {
    Ok(Sticker {
        hash: row.get("hash")?,
        lottie: row.get("lottie")?,
        media: Media {
            mime: row.get("mime")?,
            width: row.get("width")?,
            height: row.get("height")?,
            size: row
                .get::<_, Option<i64>>("size")?
                .and_then(|size| u64::try_from(size).ok()),
            direct_path: row.get("direct_path")?,
            media_key: row.get("media_key")?,
            file_sha256: row.get("file_sha256")?,
            file_enc_sha256: row.get("file_enc_sha256")?,
            ..Media::default()
        },
        sound: sound_from_row(row)?,
    })
}

/// The sound joined to a favorite's row, if it has one.
fn sound_from_row(row: &Row<'_>) -> rusqlite::Result<Option<Media>> {
    let Some(direct_path) = row.get("sound_direct_path")? else {
        return Ok(None);
    };
    Ok(Some(Media {
        mime: row.get("sound_mime")?,
        size: row
            .get::<_, Option<i64>>("sound_size")?
            .and_then(|size| u64::try_from(size).ok()),
        seconds: row.get("sound_seconds")?,
        direct_path,
        media_key: row.get("sound_media_key")?,
        file_sha256: row.get("sound_sha256")?,
        file_enc_sha256: row.get("sound_enc_sha256")?,
        ..Media::default()
    }))
}

#[cfg(test)]
mod tests {
    use natizap_protocol::{Media, Sticker};

    use super::StickerStore;

    fn sticker(byte: u8) -> Sticker {
        Sticker::of(Media {
            mime: Some("image/webp".into()),
            direct_path: format!("/v/{byte}"),
            media_key: vec![byte; 32],
            file_sha256: vec![byte; 32],
            file_enc_sha256: vec![byte; 32],
            ..Media::default()
        })
    }

    #[test]
    fn keeps_the_favorites_in_their_order() -> rusqlite::Result<()> {
        let mut store = StickerStore::in_memory()?;
        store.save(&[sticker(2), sticker(1)])?;
        assert_eq!(store.load()?, [sticker(2), sticker(1)]);
        Ok(())
    }

    #[test]
    fn keeps_a_sound_the_phones_list_does_not_say() -> rusqlite::Result<()> {
        let mut store = StickerStore::in_memory()?;
        let sounding = Sticker {
            sound: Some(Media {
                seconds: Some(2),
                ..sticker(9).media
            }),
            ..sticker(1)
        };
        store.save(std::slice::from_ref(&sounding))?;
        store.save(&[sticker(1), sticker(2)])?;
        assert_eq!(store.load()?, [sounding, sticker(2)]);

        store.save(&[sticker(2)])?;
        store.save(&[sticker(1)])?;
        assert_eq!(store.load()?, [sticker(1)]);
        Ok(())
    }

    #[test]
    fn replaces_what_it_kept() -> rusqlite::Result<()> {
        let mut store = StickerStore::in_memory()?;
        store.save(&[sticker(1), sticker(2)])?;
        store.save(&[sticker(3)])?;
        assert_eq!(store.load()?, [sticker(3)]);
        Ok(())
    }
}
