//! The channels on disk in `channels.db`: the ones followed and each one's
//! latest posts, so the Channels place opens at once and offline. Posts are
//! fetched again whenever a channel opens; the store keeps what was seen.

use std::path::Path;

use natizap_protocol::{Channel, ChannelPost, ChatId, ContentKind};
use rusqlite::{Connection, params};

/// Schema history: `MIGRATIONS[n]` upgrades a store from version `n` to
/// `n + 1`. Stores are migrated, never rebuilt.
const MIGRATIONS: &[&str] = &["CREATE TABLE channels (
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
    );"];

/// How many posts of each channel are kept.
const KEPT_POSTS: i64 = 200;

/// A post as kept and shown: what it is, its words and its small picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Post {
    pub(crate) server_id: u64,
    pub(crate) sent_at: i64,
    /// What it carries besides text; `None` when taken back.
    pub(crate) kind: Option<ContentKind>,
    pub(crate) text: Option<String>,
    /// A tiny JPEG preview of its photo or video.
    pub(crate) thumbnail: Option<Vec<u8>>,
    pub(crate) reactions: Vec<(String, u64)>,
    pub(crate) edited: bool,
}

impl Post {
    pub(crate) fn of(post: ChannelPost) -> Self {
        let (kind, text, thumbnail) = match post.content {
            Some(content) => (
                Some(content.kind),
                content.text,
                content.media.and_then(|media| media.thumbnail),
            ),
            None => (None, None, None),
        };
        Self {
            server_id: post.server_id,
            sent_at: post.sent_at,
            kind,
            text,
            thumbnail,
            reactions: post.reactions,
            edited: post.edited,
        }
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
                "INSERT OR REPLACE INTO posts VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for post in posts {
                insert.execute(params![
                    channel.as_str(),
                    i64::try_from(post.server_id).unwrap_or(i64::MAX),
                    post.sent_at,
                    post.kind.map(ContentKind::label),
                    post.text,
                    post.thumbnail,
                    reactions(&post.reactions),
                    post.edited,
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
                    thumbnail: row.get("thumbnail")?,
                    reactions: parse_reactions(&row.get::<_, String>("reactions")?),
                    edited: row.get("edited")?,
                })
            })?
            .collect()
    }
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
            kind: Some(ContentKind::Photo),
            text: Some(format!("post {server_id}")),
            thumbnail: Some(vec![1, 2, 3]),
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
}
