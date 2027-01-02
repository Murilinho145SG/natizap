use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use natizap_protocol::{ChatId, Extra, Forwarding, Media, Unread};
use rusqlite::types::Value;
use rusqlite::{Connection, TransactionBehavior, params, params_from_iter};

use crate::message::{Delivery, Message, MessageChange, Reaction, ViewOnce};

/// Every message natizap has seen, on disk.
#[derive(Debug)]
pub(crate) struct MessageStore {
    connection: Connection,
    stamps: Stamps,
    keeping: Keeping,
}

impl MessageStore {
    /// Opens the store at `path`, creating it if needed.
    pub(crate) fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    /// A store that lives only as long as the process.
    pub(crate) fn in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut connection: Connection) -> rusqlite::Result<Self> {
        // The log and its backlog open the store at once on a first run:
        // the version is read and the migrations run under one write lock,
        // which the other waits for, or both would migrate.
        connection.busy_timeout(Duration::from_secs(10))?;
        search::define_functions(&connection)?;
        let migrating = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = migrating.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let applied = usize::try_from(version).unwrap_or(0);
        for (from, migration) in MIGRATIONS.iter().enumerate().skip(applied) {
            migrating.execute_batch(migration)?;
            migrating.execute_batch(&format!("PRAGMA user_version = {};", from + 1))?;
        }
        migrating.commit()?;
        search::follow_arabic(&connection)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        Ok(Self {
            connection,
            stamps: Stamps::default(),
            keeping: Keeping::default(),
        })
    }

    /// Applies a batch of changes in one transaction.
    pub(crate) fn apply(&mut self, changes: &[MessageChange]) -> rusqlite::Result<()> {
        let tx = self.connection.transaction()?;
        for change in changes {
            match change {
                // History and live delivery can repeat a message; the first
                // copy wins, and edits and deletions are applied on top.
                MessageChange::Received(message) | MessageChange::Sending(message) => {
                    insert(&tx, message)?;
                    receipts::catch_up(&tx, &message.chat, &message.id)?;
                }
                MessageChange::Copied {
                    original,
                    better,
                    copy,
                } => {
                    copies::file(&tx, original, *better, copy)?;
                }
                MessageChange::Edited { chat, id, text, at } => {
                    kept::edit(&tx, self.keeping, chat, id, text.as_deref(), *at)?;
                }
                MessageChange::Deleted { chat, id } => kept::revoke(&tx, self.keeping, chat, id)?,
                MessageChange::Removed { chat, id } => forget::remove(&tx, chat, id)?,
                MessageChange::Accepted {
                    chat,
                    local_id,
                    id,
                    media,
                    sound,
                    secret,
                } => {
                    tx.prepare_cached(
                        "UPDATE messages SET id = ?3, delivery = 'sent',
                             secret = coalesce(?4, secret)
                         WHERE chat = ?1 AND id = ?2",
                    )?
                    .execute(params![chat.as_str(), local_id, id, secret])?;
                    if let Some(media) = media {
                        record_upload(&tx, chat, id, media)?;
                    }
                    if let Some(sound) = sound {
                        record_sound(&tx, chat, id, sound)?;
                    }
                    receipts::catch_up(&tx, chat, id)?;
                    self.stamps.claim(&tx, id)?;
                }
                MessageChange::Stamped { id, at } => self.stamps.stamp(&tx, id, *at)?,
                MessageChange::Progressed {
                    ids,
                    delivery,
                    by,
                    at,
                } => progress(&tx, ids, *delivery, by, *at)?,
                MessageChange::MediaSaved {
                    message_id,
                    copy_id,
                    file,
                    direct_path,
                } => {
                    let copy_id = copy_id.as_deref();
                    save_media(&tx, message_id, copy_id, file, direct_path.as_deref())?;
                }
                MessageChange::Pinned { message_id, pin } => {
                    tx.prepare_cached(
                        "UPDATE messages SET pinned_at = ?2, pinned_until = ?3 WHERE id = ?1",
                    )?
                    .execute(params![
                        message_id,
                        pin.map(|pin| pin.at),
                        pin.map(|pin| pin.until)
                    ])?;
                }
                MessageChange::Starred {
                    message_id,
                    starred,
                } => {
                    star(&tx, message_id, *starred)?;
                }
                MessageChange::PosterSaved { message_id, file } => {
                    save_poster(&tx, message_id, file)?;
                }
                MessageChange::Reacted {
                    message_id,
                    reactor,
                    emoji,
                    ..
                } => react(&tx, message_id, reactor.as_ref(), emoji.as_deref())?,
                MessageChange::Voted {
                    poll_id,
                    voter,
                    options,
                    cast_at,
                } => votes::record(&tx, poll_id, voter.as_ref(), options, *cast_at)?,
                MessageChange::Forgotten { chat, keep_starred } => {
                    forget::forget(&tx, chat, *keep_starred)?;
                }
                // Opened into `Voted` by `open_votes` before it is kept.
                MessageChange::VoteArrived(_) => {}
                MessageChange::Tagged { chat, tags } => tags::keep(&tx, chat, tags)?,
                MessageChange::OpenedOnce { message_id } => view_once::open(&tx, message_id)?,
                MessageChange::Rejected { chat, local_id } => reject(&tx, chat, local_id)?,
            }
        }
        tx.commit()
    }

    /// The newest `limit` messages filed under any of `chats`, oldest first.
    pub(crate) fn latest(&self, chats: &[ChatId], limit: usize) -> rusqlite::Result<Vec<Message>> {
        self.history(chats, None, limit)
    }

    /// The newest `limit` messages filed under any of `chats` and sent
    /// before the Unix second `before`, when given; oldest first.
    pub(crate) fn history(
        &self,
        chats: &[ChatId],
        before: Option<i64>,
        limit: usize,
    ) -> rusqlite::Result<Vec<Message>> {
        let placeholders = vec!["?"; chats.len()].join(", ");
        let mut statement = self.connection.prepare(&format!(
            "SELECT * FROM messages WHERE chat IN ({placeholders}) AND sent_at < ?
             ORDER BY sent_at DESC, turn DESC, rowid DESC LIMIT {limit}"
        ))?;
        let before = before.unwrap_or(i64::MAX);
        let mut messages = statement
            .query_map(
                params_from_iter(
                    chats
                        .iter()
                        .map(|chat| Value::from(chat.as_str().to_owned()))
                        .chain([Value::from(before)]),
                ),
                message_from_row,
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        messages.reverse();
        Ok(messages)
    }

    /// How many photos, videos and documents `chats` hold, and the newest
    /// `recent` photos and videos, newest first.
    pub(crate) fn media(
        &self,
        chats: &[ChatId],
        recent: usize,
    ) -> rusqlite::Result<(usize, Vec<Message>)> {
        let placeholders = vec!["?"; chats.len()].join(", ");
        let addresses = || params_from_iter(chats.iter().map(ChatId::as_str));
        let count: i64 = self.connection.query_row(
            &format!(
                "SELECT COUNT(*) FROM messages WHERE chat IN ({placeholders})
                 AND deleted = 0 AND kind IN ('Photo', 'Video', 'Document')
                 AND view_once IS NULL"
            ),
            addresses(),
            |row| row.get(0),
        )?;
        let newest = self
            .connection
            .prepare(&format!(
                "SELECT * FROM messages WHERE chat IN ({placeholders})
                 AND deleted = 0 AND kind IN ('Photo', 'Video') AND view_once IS NULL
                 ORDER BY sent_at DESC LIMIT {recent}"
            ))?
            .query_map(addresses(), message_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok((usize::try_from(count).unwrap_or_default(), newest))
    }

    /// How many messages in `chats` this account starred.
    pub(crate) fn starred_count(&self, chats: &[ChatId]) -> rusqlite::Result<usize> {
        let placeholders = vec!["?"; chats.len()].join(", ");
        let count: i64 = self.connection.query_row(
            &format!(
                "SELECT COUNT(*) FROM messages WHERE chat IN ({placeholders}) AND starred = 1"
            ),
            params_from_iter(chats.iter().map(ChatId::as_str)),
            |row| row.get(0),
        )?;
        Ok(usize::try_from(count).unwrap_or_default())
    }

    /// The messages still pinned in any of `chats` at `now` (Unix seconds),
    /// the last pinned first.
    pub(crate) fn pinned(&self, chats: &[ChatId], now: i64) -> rusqlite::Result<Vec<Message>> {
        let placeholders = vec!["?"; chats.len()].join(", ");
        let mut statement = self.connection.prepare(&format!(
            "SELECT * FROM messages WHERE chat IN ({placeholders}) AND pinned_until > ?
             ORDER BY pinned_at DESC, sent_at DESC"
        ))?;
        let mut values: Vec<Value> = chats
            .iter()
            .map(|chat| chat.as_str().to_owned().into())
            .collect();
        values.push(now.into());
        statement
            .query_map(params_from_iter(values), message_from_row)?
            .collect()
    }

    /// The reactions on each of `messages`, by message id.
    pub(crate) fn reactions(
        &self,
        messages: &[Message],
    ) -> rusqlite::Result<HashMap<String, Vec<Reaction>>> {
        let placeholders = vec!["?"; messages.len()].join(", ");
        let mut statement = self.connection.prepare(&format!(
            "SELECT message_id, reactor, emoji FROM reactions WHERE message_id IN ({placeholders})"
        ))?;
        let rows = statement.query_map(
            params_from_iter(messages.iter().map(|message| message.id.as_str())),
            |row| {
                let reactor: String = row.get(1)?;
                Ok((
                    row.get::<_, String>(0)?,
                    Reaction {
                        emoji: row.get(2)?,
                        by: (!reactor.is_empty()).then(|| ChatId::new(&reactor)),
                    },
                ))
            },
        )?;
        let mut reactions: HashMap<String, Vec<Reaction>> = HashMap::new();
        for row in rows {
            let (id, reaction) = row?;
            reactions.entry(id).or_default().push(reaction);
        }
        Ok(reactions)
    }

    /// The newest `count` messages others sent in `chats`, to acknowledge as
    /// read.
    pub(crate) fn latest_incoming(
        &self,
        chats: &[ChatId],
        count: u32,
    ) -> rusqlite::Result<Vec<Unread>> {
        let placeholders = vec!["?"; chats.len()].join(", ");
        let mut statement = self.connection.prepare(&format!(
            "SELECT id, sender FROM messages WHERE chat IN ({placeholders}) AND from_me = 0
             ORDER BY sent_at DESC LIMIT {count}"
        ))?;
        statement
            .query_map(params_from_iter(chats.iter().map(ChatId::as_str)), |row| {
                Ok(Unread {
                    id: row.get(0)?,
                    sender: row
                        .get::<_, Option<String>>(1)?
                        .map(|jid| ChatId::new(&jid)),
                })
            })?
            .collect()
    }

    /// Forgets every message.
    pub(crate) fn clear(&mut self) -> rusqlite::Result<()> {
        self.connection.execute_batch(
            "DELETE FROM messages; DELETE FROM reactions; DELETE FROM votes;
                 DELETE FROM drafts; DELETE FROM scheduled; DELETE FROM receipts;
                 DELETE FROM reminders; DELETE FROM photo_text;
                 DELETE FROM versions; DELETE FROM member_tags;",
        )
    }
}

/// Keeps `reactor`'s reaction to `message_id` (`None` is this account), or
/// forgets it when `emoji` is empty or `None`.
fn react(
    tx: &rusqlite::Transaction<'_>,
    message_id: &str,
    reactor: Option<&ChatId>,
    emoji: Option<&str>,
) -> rusqlite::Result<()> {
    let reactor = reactor.map_or("", ChatId::as_str);
    match emoji.filter(|emoji| !emoji.is_empty()) {
        Some(emoji) => tx
            .prepare_cached("INSERT OR REPLACE INTO reactions VALUES (?1, ?2, ?3)")?
            .execute(params![message_id, reactor, emoji])?,
        None => tx
            .prepare_cached("DELETE FROM reactions WHERE message_id = ?1 AND reactor = ?2")?
            .execute(params![message_id, reactor])?,
    };
    Ok(())
}

/// Keeps where the sound uploaded with message `id` lives.
fn record_sound(
    tx: &rusqlite::Transaction<'_>,
    chat: &ChatId,
    id: &str,
    sound: &Media,
) -> rusqlite::Result<()> {
    let sound = extra::encode(&Extra::Sound(Box::new(sound.clone())));
    tx.prepare_cached("UPDATE messages SET extra = ?3 WHERE chat = ?1 AND id = ?2")?
        .execute(params![chat.as_str(), id, sound])?;
    Ok(())
}

/// Marks message `local_id` as one that could not be sent.
fn reject(tx: &rusqlite::Transaction<'_>, chat: &ChatId, local_id: &str) -> rusqlite::Result<()> {
    tx.prepare_cached("UPDATE messages SET delivery = 'failed' WHERE chat = ?1 AND id = ?2")?
        .execute(params![chat.as_str(), local_id])?;
    Ok(())
}

/// Where a sent file went: what this account's other devices, and a later
/// download, need.
fn record_upload(
    tx: &rusqlite::Transaction<'_>,
    chat: &ChatId,
    id: &str,
    media: &Media,
) -> rusqlite::Result<()> {
    tx.prepare_cached(
        "UPDATE messages SET media_direct_path = ?3, media_key = ?4,
         media_sha256 = ?5, media_enc_sha256 = ?6, media_size = ?7
         WHERE chat = ?1 AND id = ?2",
    )?
    .execute(params![
        chat.as_str(),
        id,
        media.direct_path,
        media.media_key,
        media.file_sha256,
        media.file_enc_sha256,
        media.size.and_then(|size| i64::try_from(size).ok()),
    ])?;
    Ok(())
}

/// Stars or unstars a message, now or once it arrives.
fn star(tx: &rusqlite::Transaction<'_>, message_id: &str, starred: bool) -> rusqlite::Result<()> {
    tx.prepare_cached("UPDATE messages SET starred = ?2 WHERE id = ?1")?
        .execute(params![message_id, starred])?;
    tx.prepare_cached(
        "INSERT INTO stars (id, starred) VALUES (?1, ?2)
         ON CONFLICT (id) DO UPDATE SET starred = excluded.starred",
    )?
    .execute(params![message_id, starred])?;
    Ok(())
}

/// Files a message. A copy already there keeps what it holds, and only
/// gains the media details it lacks: messages filed before natizap read
/// media come again when the phone resends their history.
fn insert(tx: &rusqlite::Transaction<'_>, message: &Message) -> rusqlite::Result<()> {
    let quote = message.quote.as_ref();
    let media = message.media.as_ref();
    let hd = media.and_then(|media| media.hd_thumbnail.as_ref());
    let link = message.link.as_ref();
    tx.prepare_cached(
        "INSERT INTO messages (chat, id, from_me, sender, author, sent_at,
             kind, text, edited, deleted, delivery, quoted_id, quoted_sender,
             quoted_summary, media_mime, media_name, media_size, media_width,
             media_height, media_seconds, media_thumbnail, media_direct_path,
             media_key, media_sha256, media_enc_sha256, media_file, media_waveform,
             media_hd_thumbnail_path, media_hd_thumbnail_sha256,
             media_hd_thumbnail_enc_sha256, sender_phone, extra, forwarding, media_pages,
             link_url, link_title, link_description, link_thumbnail, secret, view_once,
             media_gif, media_round)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
             ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28,
             ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38, ?39, ?40, ?41, ?42)
             ON CONFLICT (chat, id) DO UPDATE SET
                 media_mime = coalesce(media_mime, excluded.media_mime),
                 media_name = coalesce(media_name, excluded.media_name),
                 media_size = coalesce(media_size, excluded.media_size),
                 media_width = coalesce(media_width, excluded.media_width),
                 media_height = coalesce(media_height, excluded.media_height),
                 media_seconds = coalesce(media_seconds, excluded.media_seconds),
                 media_thumbnail = coalesce(media_thumbnail, excluded.media_thumbnail),
                 media_direct_path = coalesce(media_direct_path, excluded.media_direct_path),
                 media_key = coalesce(media_key, excluded.media_key),
                 media_sha256 = coalesce(media_sha256, excluded.media_sha256),
                 media_enc_sha256 = coalesce(media_enc_sha256, excluded.media_enc_sha256),
                 media_waveform = coalesce(media_waveform, excluded.media_waveform),
                 media_hd_thumbnail_path = coalesce(media_hd_thumbnail_path, excluded.media_hd_thumbnail_path),
                 media_hd_thumbnail_sha256 = coalesce(media_hd_thumbnail_sha256, excluded.media_hd_thumbnail_sha256),
                 media_hd_thumbnail_enc_sha256 = coalesce(media_hd_thumbnail_enc_sha256, excluded.media_hd_thumbnail_enc_sha256),
                 sender_phone = coalesce(sender_phone, excluded.sender_phone),
                 extra = coalesce(extra, excluded.extra),
                 forwarding = coalesce(forwarding, excluded.forwarding),
                 media_pages = coalesce(media_pages, excluded.media_pages),
                 link_url = coalesce(link_url, excluded.link_url),
                 link_title = coalesce(link_title, excluded.link_title),
                 link_description = coalesce(link_description, excluded.link_description),
                 link_thumbnail = coalesce(link_thumbnail, excluded.link_thumbnail),
                 secret = coalesce(secret, excluded.secret),
                 view_once = coalesce(view_once, excluded.view_once),
                 media_gif = coalesce(media_gif, excluded.media_gif), media_round = coalesce(media_round, excluded.media_round)",
    )?
    .execute(params![
        message.chat.as_str(),
        message.id,
        message.from_me,
        message.sender.as_ref().map(ChatId::as_str),
        message.author,
        message.sent_at,
        message.kind.label(),
        message.text,
        message.edited,
        message.deleted,
        message.delivery.name(),
        quote.map(|quote| &quote.id),
        quote
            .and_then(|quote| quote.sender.as_ref())
            .map(ChatId::as_str),
        quote.and_then(|quote| quote.summary.as_ref()),
        media.and_then(|media| media.mime.as_ref()),
        media.and_then(|media| media.file_name.as_ref()),
        media
            .and_then(|media| media.size)
            .and_then(|size| i64::try_from(size).ok()),
        media.and_then(|media| media.width),
        media.and_then(|media| media.height),
        media.and_then(|media| media.seconds),
        media.and_then(|media| media.thumbnail.as_ref()),
        media.map(|media| &media.direct_path),
        media.map(|media| &media.media_key),
        media.map(|media| &media.file_sha256),
        media.map(|media| &media.file_enc_sha256),
        message
            .media_file
            .as_ref()
            .map(|file| file.to_string_lossy()),
        media.and_then(|media| media.waveform.as_ref()),
        hd.map(|hd| &hd.direct_path),
        hd.map(|hd| &hd.sha256),
        hd.map(|hd| &hd.enc_sha256),
        message.sender_phone.as_ref().map(ChatId::as_str),
        message.extra.as_ref().map(extra::encode),
        message.forwarding.map(|forwarding| match forwarding {
            Forwarding::Once => 1,
            Forwarding::Often => 2,
        }),
        media.and_then(|media| media.pages),
        link.and_then(|link| link.url.as_ref()),
        link.and_then(|link| link.title.as_ref()),
        link.and_then(|link| link.description.as_ref()),
        link.and_then(|link| link.thumbnail.as_ref()),
        message.secret,
        message.view_once.map(ViewOnce::code),
        media.map(|media| media.gif).filter(|gif| *gif),
        media.map(|media| media.round).filter(|round| *round),
    ])?;

    Ok(())
}

mod copies;
mod extra;
mod votes;

pub(crate) use votes::Vote;
mod backlog;
mod drafts;
mod kept;
mod photo_text;
pub(crate) use kept::{Keeping, Version};
mod quick;
mod transcripts;
pub(crate) use quick::QuickReply;
mod receipts;
mod reminders;
pub(crate) use reminders::Reminder;
mod stamps;
use stamps::Stamps;
mod scheduled;
pub(crate) use scheduled::Scheduled;
mod forget;
mod gifs;
mod library;
mod oldest;
mod rows;
mod schema;
mod search;
mod tags;
mod view_once;

use rows::message_from_row;
use schema::MIGRATIONS;

/// Moves messages this account sent forward to `delivery`, as `by`'s
/// phone said at `at`, and keeps who got and read each.
fn progress(
    tx: &rusqlite::Transaction<'_>,
    ids: &[String],
    delivery: Delivery,
    by: &ChatId,
    at: i64,
) -> rusqlite::Result<()> {
    receipts::keep(tx, ids, by, delivery, at)?;
    // Receipts arrive out of order; a message only moves forward.
    let behind: Vec<&str> = Delivery::ALL
        .into_iter()
        .filter(|state| (Delivery::Sending..delivery).contains(state))
        .map(Delivery::name)
        .collect();
    let mut progress = tx.prepare_cached(&format!(
        "UPDATE messages SET delivery = ?1
         WHERE id = ?2 AND from_me = 1 AND delivery IN ('{}')",
        behind.join("', '")
    ))?;
    for id in ids {
        progress.execute(params![delivery.name(), id])?;
    }
    Ok(())
}

/// Records where a still of `message_id`'s video was saved.
fn save_poster(
    tx: &rusqlite::Transaction<'_>,
    message_id: &str,
    file: &Path,
) -> rusqlite::Result<()> {
    tx.prepare_cached("UPDATE messages SET media_poster = ?2 WHERE id = ?1")?
        .execute(params![message_id, file.to_string_lossy()])
        .map(drop)
}

/// Records where `message_id`'s attachment was downloaded to, and the link
/// it now lives at when it had to be uploaded again.
fn save_media(
    tx: &rusqlite::Transaction<'_>,
    message_id: &str,
    copy_id: Option<&str>,
    file: &Path,
    direct_path: Option<&str>,
) -> rusqlite::Result<()> {
    tx.prepare_cached(
        "UPDATE messages SET media_file = ?2, \
         media_direct_path = COALESCE(?3, media_direct_path) \
         WHERE id = ?1 AND media_copy_id IS ?4",
    )?
    .execute(params![
        message_id,
        file.to_string_lossy(),
        direct_path,
        copy_id
    ])
    .map(drop)
}

#[cfg(test)]
mod tests;
