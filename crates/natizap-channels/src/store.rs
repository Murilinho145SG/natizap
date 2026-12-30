//! The channels on disk in `channels.db`: the ones followed and each one's
//! latest posts, so the Channels place opens at once and offline. Posts are
//! fetched again whenever a channel opens; the store keeps what was seen.

use std::path::Path;

use natizap_protocol::{
    Channel, ChannelPost, ChatId, ContentKind, HdThumbnail, LinkPreview, Media,
};
use rusqlite::{Connection, Row, params};

/// Schema history: `MIGRATIONS[n]` upgrades a store from version `n` to
/// `n + 1`. Stores are migrated, never rebuilt.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE channels (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        description TEXT,
        followers INTEGER NOT NULL,
        verified INTEGER NOT NULL,
        invite TEXT,
        muted INTEGER NOT NULL
    );
    CREATE TABLE posts (
        channel TEXT NOT NULL,
        server_id INTEGER NOT NULL,
        sent_at INTEGER NOT NULL,
        kind TEXT,
        text TEXT,
        thumbnail BLOB,
        reactions TEXT NOT NULL,
        edited INTEGER NOT NULL,
        PRIMARY KEY (channel, server_id)
    );",
    "ALTER TABLE posts ADD COLUMN media_mime TEXT;
    ALTER TABLE posts ADD COLUMN media_size INTEGER;
    ALTER TABLE posts ADD COLUMN media_width INTEGER;
    ALTER TABLE posts ADD COLUMN media_height INTEGER;
    ALTER TABLE posts ADD COLUMN media_path TEXT;
    ALTER TABLE posts ADD COLUMN media_key BLOB;
    ALTER TABLE posts ADD COLUMN media_sha256 BLOB;
    ALTER TABLE posts ADD COLUMN media_enc_sha256 BLOB;
    ALTER TABLE posts ADD COLUMN still_path TEXT;
    ALTER TABLE posts ADD COLUMN still_sha256 BLOB;
    ALTER TABLE posts ADD COLUMN still_enc_sha256 BLOB;
    ALTER TABLE posts ADD COLUMN link_url TEXT;
    ALTER TABLE posts ADD COLUMN link_title TEXT;
    ALTER TABLE posts ADD COLUMN link_description TEXT;
    ALTER TABLE posts ADD COLUMN link_thumbnail BLOB;",
    "ALTER TABLE posts ADD COLUMN media_seconds INTEGER;
    ALTER TABLE posts ADD COLUMN media_file_name TEXT;
    ALTER TABLE posts ADD COLUMN media_waveform BLOB;
    ALTER TABLE posts ADD COLUMN media_gif INTEGER NOT NULL DEFAULT 0;",
];

/// How many posts of each channel are kept.
const KEPT_POSTS: i64 = 200;

/// A post as kept and shown: what it is, its words, its photo or video and
/// the page it links to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Post {
    pub(crate) server_id: u64,
    pub(crate) sent_at: i64,
    /// What it carries besides text; `None` when taken back.
    pub(crate) kind: Option<ContentKind>,
    pub(crate) text: Option<String>,
    /// Its photo, video or other file, with a tiny preview of it.
    pub(crate) media: Option<Media>,
    /// The page it links to.
    pub(crate) link: Option<LinkPreview>,
    pub(crate) reactions: Vec<(String, u64)>,
    pub(crate) edited: bool,
}

impl Post {
    pub(crate) fn of(post: ChannelPost) -> Self {
        let (kind, text, media, link) = match post.content {
            Some(content) => (
                Some(content.kind),
                content.text,
                content.media,
                content.link,
            ),
            None => (None, None, None, None),
        };
        Self {
            server_id: post.server_id,
            sent_at: post.sent_at,
            kind,
            text,
            media,
            link,
            reactions: post.reactions,
            edited: post.edited,
        }
    }

    /// Its file cannot be fetched: natizap kept no word of where the files
    /// of channel posts are before it showed them.
    pub(crate) fn lacks_media(&self) -> bool {
        self.media.is_none()
            && matches!(
                self.kind,
                Some(ContentKind::Photo | ContentKind::Video | ContentKind::Sticker)
            )
    }
}

pub(crate) struct Store {
    connection: Connection,
}

impl Store {
    pub(crate) fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub(crate) fn in_memory() -> rusqlite::Result<Self> {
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
        connection.pragma_update(None, "journal_mode", "WAL")?;
        Ok(Self { connection })
    }

    /// Makes `channels` the ones followed, forgetting the posts of those
    /// no longer among them.
    pub(crate) fn follow(&mut self, channels: &[Channel]) -> rusqlite::Result<()> {
        let tx = self.connection.transaction()?;
        tx.execute("DELETE FROM channels", [])?;
        {
            let mut insert =
                tx.prepare_cached("INSERT INTO channels VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?;
            for channel in channels {
                insert.execute(params![
                    channel.id.as_str(),
                    channel.name,
                    channel.description,
                    i64::try_from(channel.followers).unwrap_or(i64::MAX),
                    channel.verified,
                    channel.invite,
                    channel.muted,
                ])?;
            }
        }
        tx.execute(
            "DELETE FROM posts WHERE channel NOT IN (SELECT id FROM channels)",
            [],
        )?;
        tx.commit()
    }

    /// The channels followed, by name.
    pub(crate) fn channels(&self) -> rusqlite::Result<Vec<Channel>> {
        self.connection
            .prepare("SELECT * FROM channels ORDER BY name COLLATE NOCASE")?
            .query_map([], |row| {
                Ok(Channel {
                    id: ChatId::new(&row.get::<_, String>("id")?),
                    name: row.get("name")?,
                    description: row.get("description")?,
                    followers: u64::try_from(row.get::<_, i64>("followers")?).unwrap_or(0),
                    verified: row.get("verified")?,
                    invite: row.get("invite")?,
                    muted: row.get("muted")?,
                    // Its picture is kept on disk, named after the channel.
                    picture: None,
                })
            })?
            .collect()
    }

    /// Keeps `posts` of `channel`, the newer word replacing what was kept,
    /// and only its latest posts.
    pub(crate) fn keep(&mut self, channel: &ChatId, posts: &[Post]) -> rusqlite::Result<()> {
        let tx = self.connection.transaction()?;
        {
            let mut insert = tx.prepare_cached(
                "INSERT OR REPLACE INTO posts (
                    channel, server_id, sent_at, kind, text, thumbnail, reactions, edited,
                    media_mime, media_size, media_width, media_height, media_path,
                    media_key, media_sha256, media_enc_sha256,
                    still_path, still_sha256, still_enc_sha256,
                    link_url, link_title, link_description, link_thumbnail,
                    media_seconds, media_file_name, media_waveform, media_gif)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                    ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27)",
            )?;
            for post in posts {
                let media = post.media.as_ref();
                let still = media.and_then(|media| media.hd_thumbnail.as_ref());
                let link = post.link.as_ref();
                insert.execute(params![
                    channel.as_str(),
                    i64::try_from(post.server_id).unwrap_or(i64::MAX),
                    post.sent_at,
                    post.kind.map(ContentKind::label),
                    post.text,
                    media.and_then(|media| media.thumbnail.as_ref()),
                    reactions(&post.reactions),
                    post.edited,
                    media.and_then(|media| media.mime.as_ref()),
                    media.and_then(|media| i64::try_from(media.size?).ok()),
                    media.and_then(|media| media.width),
                    media.and_then(|media| media.height),
                    media.map(|media| &media.direct_path),
                    media.map(|media| &media.media_key),
                    media.map(|media| &media.file_sha256),
                    media.map(|media| &media.file_enc_sha256),
                    still.map(|still| &still.direct_path),
                    still.map(|still| &still.sha256),
                    still.map(|still| &still.enc_sha256),
                    link.and_then(|link| link.url.as_ref()),
                    link.and_then(|link| link.title.as_ref()),
                    link.and_then(|link| link.description.as_ref()),
                    link.and_then(|link| link.thumbnail.as_ref()),
                    media.and_then(|media| media.seconds),
                    media.and_then(|media| media.file_name.as_ref()),
                    media.and_then(|media| media.waveform.as_ref()),
                    media.is_some_and(|media| media.gif),
                ])?;
            }
        }
        tx.execute(
            "DELETE FROM posts WHERE channel = ?1 AND server_id NOT IN
                (SELECT server_id FROM posts WHERE channel = ?1
                    ORDER BY server_id DESC LIMIT ?2)",
            params![channel.as_str(), KEPT_POSTS],
        )?;
        tx.commit()
    }

    /// The posts kept, each by its channel and number.
    pub(crate) fn kept(&self) -> rusqlite::Result<Vec<(ChatId, u64)>> {
        self.connection
            .prepare("SELECT channel, server_id FROM posts")?
            .query_map([], |row| {
                let channel = ChatId::new(&row.get::<_, String>(0)?);
                Ok((channel, u64::try_from(row.get::<_, i64>(1)?).unwrap_or(0)))
            })?
            .collect()
    }

    /// `channel`'s posts kept, newest first.
    pub(crate) fn posts(&self, channel: &ChatId) -> rusqlite::Result<Vec<Post>> {
        self.connection
            .prepare("SELECT * FROM posts WHERE channel = ?1 ORDER BY server_id DESC")?
            .query_map(params![channel.as_str()], |row| {
                Ok(Post {
                    server_id: u64::try_from(row.get::<_, i64>("server_id")?).unwrap_or(0),
                    sent_at: row.get("sent_at")?,
                    kind: row
                        .get::<_, Option<String>>("kind")?
                        .and_then(|label| ContentKind::from_label(&label)),
                    text: row.get("text")?,
                    media: media(row)?,
                    link: link(row)?,
                    reactions: parse_reactions(&row.get::<_, String>("reactions")?),
                    edited: row.get("edited")?,
                })
            })?
            .collect()
    }
}

/// The file of the post in `row`, when it has one that can be fetched.
fn media(row: &Row<'_>) -> rusqlite::Result<Option<Media>> {
    let Some(direct_path) = row.get("media_path")? else {
        return Ok(None);
    };
    let still = row
        .get::<_, Option<String>>("still_path")?
        .map(|direct_path| {
            Ok::<_, rusqlite::Error>(HdThumbnail {
                direct_path,
                sha256: row.get("still_sha256")?,
                enc_sha256: row.get("still_enc_sha256")?,
            })
        })
        .transpose()?;
    Ok(Some(Media {
        mime: row.get("media_mime")?,
        size: row
            .get::<_, Option<i64>>("media_size")?
            .and_then(|size| u64::try_from(size).ok()),
        width: row.get("media_width")?,
        height: row.get("media_height")?,
        seconds: row.get("media_seconds")?,
        file_name: row.get("media_file_name")?,
        waveform: row.get("media_waveform")?,
        gif: row.get("media_gif")?,
        thumbnail: row.get("thumbnail")?,
        hd_thumbnail: still,
        direct_path,
        media_key: row.get("media_key")?,
        file_sha256: row.get("media_sha256")?,
        file_enc_sha256: row.get("media_enc_sha256")?,
        ..Media::default()
    }))
}

/// The page the post in `row` links to.
fn link(row: &Row<'_>) -> rusqlite::Result<Option<LinkPreview>> {
    let link = LinkPreview {
        url: row.get("link_url")?,
        title: row.get("link_title")?,
        description: row.get("link_description")?,
        thumbnail: row.get("link_thumbnail")?,
    };
    Ok((link.title.is_some() || link.thumbnail.is_some()).then_some(link))
}

/// Reactions as kept: one `emoji<TAB>count` line each.
fn reactions(reactions: &[(String, u64)]) -> String {
    reactions
        .iter()
        .map(|(emoji, count)| format!("{emoji}\t{count}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse_reactions(text: &str) -> Vec<(String, u64)> {
    text.lines()
        .filter_map(|line| {
            let (emoji, count) = line.split_once('\t')?;
            Some((emoji.to_owned(), count.parse().ok()?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(id: &str, name: &str) -> Channel {
        Channel {
            id: ChatId::new(id),
            name: name.into(),
            description: None,
            followers: 1200,
            verified: true,
            invite: Some("0029Va".into()),
            muted: false,
            picture: None,
        }
    }

    fn post(server_id: u64) -> Post {
        Post {
            server_id,
            sent_at: 1_700_000_000 + i64::try_from(server_id).unwrap_or(0),
            kind: Some(ContentKind::Video),
            text: Some(format!("post {server_id}")),
            media: Some(Media {
                mime: Some("video/mp4".into()),
                size: Some(9000),
                width: Some(1280),
                height: Some(720),
                seconds: Some(12),
                gif: true,
                thumbnail: Some(vec![1, 2, 3]),
                hd_thumbnail: Some(HdThumbnail {
                    direct_path: "/o1/still".into(),
                    sha256: vec![5; 32],
                    enc_sha256: Vec::new(),
                }),
                direct_path: "/o1/video".into(),
                file_sha256: vec![4; 32],
                ..Media::default()
            }),
            link: Some(LinkPreview {
                url: Some("https://natizap.dev".into()),
                title: Some("natizap".into()),
                description: None,
                thumbnail: Some(vec![7, 8]),
            }),
            reactions: vec![("❤️".into(), 40), ("👍".into(), 7)],
            edited: server_id == 2,
        }
    }

    #[test]
    fn keeps_channels_and_their_latest_posts() -> rusqlite::Result<()> {
        let mut store = Store::in_memory()?;
        let (news, art) = (
            channel("1@newsletter", "news"),
            channel("2@newsletter", "Art"),
        );
        store.follow(&[news.clone(), art.clone()])?;
        assert_eq!(
            store.channels()?,
            [art.clone(), news.clone()],
            "by name, any case"
        );

        store.keep(&news.id, &[post(1), post(2)])?;
        store.keep(&news.id, &[post(3)])?;
        let posts = store.posts(&news.id)?;
        assert_eq!(posts, [post(3), post(2), post(1)]);

        store.follow(std::slice::from_ref(&art))?;
        assert_eq!(
            store.posts(&news.id)?.len(),
            0,
            "an unfollowed channel's posts go"
        );
        Ok(())
    }

    #[test]
    fn posts_kept_before_their_files_were_say_so() -> rusqlite::Result<()> {
        let connection = Connection::open_in_memory()?;
        connection.execute_batch(MIGRATIONS[0])?;
        connection.execute_batch(
            "INSERT INTO posts VALUES
                ('1@newsletter', 1, 10, 'Photo', 'old', NULL, '', 0),
                ('1@newsletter', 2, 20, 'Message', 'words', NULL, '', 0);
             PRAGMA user_version = 1;",
        )?;
        let posts = Store::init(connection)?.posts(&ChatId::new("1@newsletter"))?;
        let told: Vec<_> = posts
            .iter()
            .map(|post| (post.text.as_deref(), post.lacks_media()))
            .collect();
        assert_eq!(told, [(Some("words"), false), (Some("old"), true)]);
        Ok(())
    }
}
