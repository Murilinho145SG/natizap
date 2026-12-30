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
    // Packs made on this computer, with their stickers whole: one may be
    // in no other place.
    "CREATE TABLE packs (id INTEGER PRIMARY KEY, name TEXT NOT NULL, author TEXT NOT NULL);
    CREATE TABLE pack_stickers (
        pack INTEGER NOT NULL,
        hash TEXT NOT NULL,
        position INTEGER NOT NULL,
        mime TEXT,
        width INTEGER,
        height INTEGER,
        size INTEGER,
        direct_path TEXT NOT NULL,
        media_key BLOB NOT NULL,
        file_sha256 BLOB NOT NULL,
        file_enc_sha256 BLOB NOT NULL,
        lottie INTEGER NOT NULL,
        sound_mime TEXT,
        sound_size INTEGER,
        sound_seconds INTEGER,
        sound_direct_path TEXT,
        sound_media_key BLOB,
        sound_sha256 BLOB,
        sound_enc_sha256 BLOB,
        PRIMARY KEY (pack, hash)
    );",
];

/// A pack as it is on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredPack {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) author: String,
    /// Oldest first.
    pub(crate) stickers: Vec<Sticker>,
}

/// The favorites and the packs on disk.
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

    /// The packs, oldest first.
    pub(crate) fn packs(&self) -> rusqlite::Result<Vec<StoredPack>> {
        let mut packs: Vec<StoredPack> = self
            .connection
            .prepare("SELECT id, name, author FROM packs ORDER BY id")?
            .query_map([], |row| {
                Ok(StoredPack {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    author: row.get(2)?,
                    stickers: Vec::new(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        for pack in &mut packs {
            pack.stickers = self
                .connection
                .prepare_cached("SELECT * FROM pack_stickers WHERE pack = ?1 ORDER BY position")?
                .query_map([pack.id], sticker_from_row)?
                .collect::<rusqlite::Result<_>>()?;
        }
        Ok(packs)
    }

    /// Keeps `pack` as it is now, in place of what was kept of it.
    pub(crate) fn save_pack(&mut self, pack: &StoredPack) -> rusqlite::Result<()> {
        let tx = self.connection.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO packs VALUES (?1, ?2, ?3)",
            params![pack.id, pack.name, pack.author],
        )?;
        tx.execute("DELETE FROM pack_stickers WHERE pack = ?1", [pack.id])?;
        for (position, sticker) in pack.stickers.iter().enumerate() {
            let (media, sound) = (&sticker.media, sticker.sound.as_ref());
            tx.execute(
                "INSERT INTO pack_stickers VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                     ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
                params![
                    pack.id,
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
                    sound.and_then(|sound| sound.mime.as_ref()),
                    sound
                        .and_then(|sound| sound.size)
                        .and_then(|size| i64::try_from(size).ok()),
                    sound.and_then(|sound| sound.seconds),
                    sound.map(|sound| &sound.direct_path),
                    sound.map(|sound| &sound.media_key),
                    sound.map(|sound| &sound.file_sha256),
                    sound.map(|sound| &sound.file_enc_sha256),
                ],
            )?;
        }
        tx.commit()
    }

    /// Forgets the pack `id` and what was in it.
    pub(crate) fn delete_pack(&mut self, id: i64) -> rusqlite::Result<()> {
        let tx = self.connection.transaction()?;
        tx.execute("DELETE FROM packs WHERE id = ?1", [id])?;
        tx.execute("DELETE FROM pack_stickers WHERE pack = ?1", [id])?;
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

    use super::{StickerStore, StoredPack};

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
    fn keeps_packs_apart_from_the_favorites() -> rusqlite::Result<()> {
        let mut store = StickerStore::in_memory()?;
        let sounding = Sticker {
            sound: Some(sticker(9).media),
            ..sticker(1)
        };
        let cats = StoredPack {
            id: 1,
            name: "Cats".into(),
            author: "Ana".into(),
            stickers: vec![sticker(2), sounding],
        };
        let dogs = StoredPack {
            id: 2,
            name: "Dogs".into(),
            author: String::new(),
            stickers: vec![sticker(2)],
        };
        store.save_pack(&cats)?;
        store.save_pack(&dogs)?;
        // The phone's list of favorites changes nothing in a pack.
        store.save(&[])?;
        assert_eq!(store.packs()?, [cats.clone(), dogs.clone()]);

        let renamed = StoredPack {
            name: "Kittens".into(),
            stickers: vec![sticker(2)],
            ..cats
        };
        store.save_pack(&renamed)?;
        store.delete_pack(2)?;
        assert_eq!(store.packs()?, [renamed]);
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
