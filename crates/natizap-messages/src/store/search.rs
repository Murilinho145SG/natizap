//! Finding messages by their text, in one chat or in every chat, through
//! the trigram indexes: `messages_fts`, and `messages_arabic` for Arabic.

use natizap_protocol::ChatId;
use rusqlite::functions::{Context, FunctionFlags};
use rusqlite::types::Value;
use rusqlite::{Connection, params_from_iter};

use super::{MessageStore, message_from_row};
use crate::message::Message;
use crate::text_search::{Case, Kind, folded, loosened, needs_loosening};

/// The fewest characters a trigram index can look up; shorter queries
/// read the chat's messages one by one.
const TRIGRAM: usize = 3;

/// `query` as an FTS5 string: one run of characters, whatever it holds.
fn run_of(query: &str) -> Value {
    Value::from(format!("\"{}\"", query.replace('"', "\"\"")))
}

/// Every way of writing `query` with each letter small or capital.
fn spellings(query: &str) -> Vec<String> {
    query.chars().fold(vec![String::new()], |spelled, ch| {
        let lower: String = ch.to_lowercase().collect();
        let upper: String = ch.to_uppercase().collect();
        let forms = if lower == upper {
            vec![lower]
        } else {
            vec![lower, upper]
        };
        spelled
            .iter()
            .flat_map(|start| forms.iter().map(move |form| format!("{start}{form}")))
            .collect()
    })
}

impl MessageStore {
    /// The messages whose text holds `query`, newest first, at most
    /// `limit`: in `chats` when given, else in every chat but status
    /// updates.
    pub(crate) fn search(
        &self,
        chats: Option<&[ChatId]>,
        query: &str,
        case: Case,
        kind: Kind,
        limit: usize,
    ) -> rusqlite::Result<Vec<Message>> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let mut values: Vec<Value> = Vec::new();
        let (source, matching) = if case == Case::Insensitive && needs_loosening(query) {
            let loose = loosened(query);
            if loose.chars().count() >= TRIGRAM {
                values.push(run_of(&loose));
                (
                    "messages_arabic JOIN messages ON messages.rowid = messages_arabic.rowid",
                    "messages_arabic MATCH ?".to_owned(),
                )
            } else {
                // Too short for the index: every message is read loosened.
                values.extend([Value::from(loose.clone()), Value::from(loose)]);
                (
                    "messages",
                    "(instr(arabic(messages.text), ?) > 0
                      OR instr(arabic(messages.media_name), ?) > 0)"
                        .to_owned(),
                )
            }
        } else if query.chars().count() >= TRIGRAM {
            values.push(run_of(query));
            (
                "messages_fts JOIN messages ON messages.rowid = messages_fts.rowid",
                "messages_fts MATCH ?".to_owned(),
            )
        } else {
            // Too short for the index. SQLite folds ASCII letters only, so
            // every way of writing the query's one or two characters is
            // looked for, at most four.
            let spellings = match case {
                Case::Sensitive => vec![query.to_owned()],
                Case::Insensitive => spellings(query),
            };
            let tests = vec![
                "instr(messages.text, ?) > 0 OR instr(messages.media_name, ?) > 0";
                spellings.len()
            ]
            .join(" OR ");
            values.extend(
                spellings
                    .into_iter()
                    .flat_map(|spelling| [Value::from(spelling.clone()), Value::from(spelling)]),
            );
            ("messages", format!("({tests})"))
        };
        let scope = scope(chats, &mut values);
        // A case-sensitive search drops some of what the index finds, so
        // it asks for more to fill `limit`.
        let asked = match case {
            Case::Sensitive => limit.saturating_mul(4),
            Case::Insensitive => limit,
        };
        values.push(Value::from(i64::try_from(asked).unwrap_or(i64::MAX)));
        let found: Vec<Message> = self
            .connection
            .prepare(&format!(
                "SELECT messages.* FROM {source}
                 WHERE {matching} AND {scope} AND {kind} AND messages.deleted = 0
                 ORDER BY messages.sent_at DESC LIMIT ?",
                kind = kind.sql()
            ))?
            .query_map(params_from_iter(values), message_from_row)?
            .collect::<rusqlite::Result<_>>()?;
        let mut found: Vec<Message> = found
            .into_iter()
            .filter(|message| {
                let name = message
                    .media
                    .as_ref()
                    .and_then(|media| media.file_name.as_deref());
                [message.text.as_deref(), name]
                    .into_iter()
                    .flatten()
                    .any(|text| case.finds(text, query))
            })
            .take(limit)
            .collect();
        for photo in self.photo_matches(chats, query, kind, limit)? {
            if !found.iter().any(|message| message.id == photo.id) {
                found.push(photo);
            }
        }
        found.sort_by_key(|message| std::cmp::Reverse(message.sent_at));
        found.truncate(limit);
        Ok(found)
    }

    /// The photos whose text, as read, holds `query`, newest first. Read
    /// text has no reliable capitals nor accents, so neither counts.
    fn photo_matches(
        &self,
        chats: Option<&[ChatId]>,
        query: &str,
        kind: Kind,
        limit: usize,
    ) -> rusqlite::Result<Vec<Message>> {
        let mut values = vec![Value::from(folded(query))];
        let scope = scope(chats, &mut values);
        values.push(Value::from(i64::try_from(limit).unwrap_or(i64::MAX)));
        self.connection
            .prepare(&format!(
                "SELECT messages.* FROM photo_text
                 JOIN messages ON messages.id = photo_text.message_id
                 WHERE instr(photo_text.folded, ?) > 0 AND {scope} AND {kind}
                   AND messages.deleted = 0
                 ORDER BY messages.sent_at DESC LIMIT ?",
                kind = kind.sql()
            ))?
            .query_map(params_from_iter(values), message_from_row)?
            .collect()
    }
}

/// Defines what the store's SQL calls: `arabic(text)`, the text loosened as
/// search compares it when it holds Arabic, else NULL.
pub(super) fn define_functions(connection: &Connection) -> rusqlite::Result<()> {
    connection.create_scalar_function(
        "arabic",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |context: &Context<'_>| {
            let text = context.get_raw(0).as_str_or_null()?;
            Ok(text.filter(|text| needs_loosening(text)).map(loosened))
        },
    )
}

/// Keeps `messages_arabic` in step with every write `connection` makes.
/// The triggers are the connection's own, not the file's: they call
/// `arabic`, which an older natizap opening the same file lacks, and its
/// writes would fail.
pub(super) fn follow_arabic(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute_batch(
        "CREATE TEMP TRIGGER messages_arabic_insert AFTER INSERT ON main.messages
         WHEN arabic(new.text) IS NOT NULL OR arabic(new.media_name) IS NOT NULL BEGIN
            INSERT OR REPLACE INTO messages_arabic (rowid, text, media_name)
                VALUES (new.rowid, arabic(new.text), arabic(new.media_name));
         END;
         CREATE TEMP TRIGGER messages_arabic_delete AFTER DELETE ON main.messages
         WHEN arabic(old.text) IS NOT NULL OR arabic(old.media_name) IS NOT NULL BEGIN
            DELETE FROM messages_arabic WHERE rowid = old.rowid;
         END;
         CREATE TEMP TRIGGER messages_arabic_update AFTER UPDATE OF text, media_name
         ON main.messages
         WHEN arabic(new.text) IS NOT NULL OR arabic(new.media_name) IS NOT NULL BEGIN
            INSERT OR REPLACE INTO messages_arabic (rowid, text, media_name)
                VALUES (new.rowid, arabic(new.text), arabic(new.media_name));
         END;
         CREATE TEMP TRIGGER messages_arabic_left AFTER UPDATE OF text, media_name
         ON main.messages
         WHEN arabic(new.text) IS NULL AND arabic(new.media_name) IS NULL
            AND (arabic(old.text) IS NOT NULL OR arabic(old.media_name) IS NOT NULL) BEGIN
            DELETE FROM messages_arabic WHERE rowid = old.rowid;
         END;",
    )
}

/// The SQL test keeping messages in `chats` when given, else in every chat
/// but status updates; its values go on `values`.
fn scope(chats: Option<&[ChatId]>, values: &mut Vec<Value>) -> String {
    match chats {
        Some(chats) => {
            values.extend(
                chats
                    .iter()
                    .map(|chat| Value::from(chat.as_str().to_owned())),
            );
            format!("messages.chat IN ({})", vec!["?"; chats.len()].join(", "))
        }
        None => "messages.chat NOT LIKE '%@broadcast'".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{ids, message};
    use super::*;
    use crate::message::MessageChange;

    #[test]
    fn finds_arabic_with_or_without_its_marks() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        store.apply(&[
            MessageChange::Received(message("1@lid", "a", 10, "سنلتقي غدًا في المكتبة")),
            MessageChange::Received(message("1@lid", "b", 20, "اتصل بأحمد")),
            MessageChange::Received(message("1@lid", "c", 30, "لا شيء هنا")),
        ])?;
        let found = |store: &MessageStore, query| {
            store
                .search(None, query, Case::Insensitive, Kind::Any, 10)
                .map(|found| {
                    ids(&found)
                        .into_iter()
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                })
        };
        assert_eq!(found(&store, "غدا")?, ["a"]);
        assert_eq!(found(&store, "المكتبه")?, ["a"]);
        assert_eq!(found(&store, "باحمد")?, ["b"]);
        assert_eq!(
            ids(&store.search(None, "غدا", Case::Sensitive, Kind::Any, 10)?),
            Vec::<&str>::new()
        );
        Ok(())
    }

    #[test]
    fn arabic_digits_and_short_words_are_found() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        store.apply(&[
            MessageChange::Received(message("1@lid", "a", 10, "الموعد ٢٠٢٦ مساءً")),
            MessageChange::Received(message("1@lid", "b", 20, "٢٠٢٦")),
            MessageChange::Received(message("1@lid", "c", 30, "hello")),
        ])?;
        let found = |query| store.search(None, query, Case::Insensitive, Kind::Any, 10);
        assert_eq!(ids(&found("٢٠٢٦")?), ["b", "a"]);
        assert_eq!(ids(&found("ما")?), Vec::<&str>::new());
        assert_eq!(ids(&found("سا")?), ["a"]);
        Ok(())
    }

    #[test]
    fn arabic_edits_and_deletions_change_what_is_found() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        let edited = |id: &str, text: &str| MessageChange::Edited {
            chat: ChatId::new("1@lid"),
            id: id.into(),
            text: Some(text.into()),
            at: 100,
        };
        store.apply(&[
            MessageChange::Received(message("1@lid", "a", 10, "سنلتقي غدًا")),
            MessageChange::Received(message("1@lid", "b", 20, "hello")),
            MessageChange::Received(message("1@lid", "c", 30, "غدًا")),
            edited("a", "tomorrow"),
            edited("b", "إلى الغَد"),
            edited("b", "إلى المدرسة"),
            MessageChange::Deleted {
                chat: ChatId::new("1@lid"),
                id: "c".into(),
            },
        ])?;
        let found = |query| store.search(None, query, Case::Insensitive, Kind::Any, 10);
        assert_eq!(ids(&found("غدا")?), Vec::<&str>::new());
        assert_eq!(ids(&found("الغد")?), Vec::<&str>::new());
        assert_eq!(ids(&found("المدرسه")?), ["b"]);
        assert_eq!(ids(&found("tomorrow")?), ["a"]);
        // The index itself forgets them, not only the search's last look.
        let indexed: i64 = store.connection.query_row(
            "SELECT count(*) FROM messages_arabic WHERE messages_arabic MATCH '\"غدا\"'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(indexed, 0);
        Ok(())
    }

    #[test]
    fn arabic_kept_before_the_index_is_found() -> rusqlite::Result<()> {
        use super::super::schema::MIGRATIONS;

        let before = MIGRATIONS
            .iter()
            .position(|migration| migration.contains("messages_arabic"))
            .unwrap_or_default();
        let connection = Connection::open_in_memory()?;
        for migration in &MIGRATIONS[..before] {
            connection.execute_batch(migration)?;
        }
        connection.pragma_update(None, "user_version", i64::try_from(before).unwrap_or(0))?;
        connection.execute(
            "INSERT INTO messages (chat, id, from_me, sent_at, kind, text, edited, deleted, delivery)
             VALUES ('1@lid', 'a', 0, 10, 'Text', 'سنلتقي غدًا', 0, 0, 'none')",
            [],
        )?;
        let store = MessageStore::init(connection)?;
        let found = store.search(None, "غدا", Case::Insensitive, Kind::Any, 10)?;
        assert_eq!(ids(&found), ["a"]);
        Ok(())
    }

    #[test]
    fn nothing_kept_in_the_file_needs_this_natizap() -> rusqlite::Result<()> {
        // An older natizap knows no `arabic`: a trigger calling it would
        // make it lose every message it receives.
        let store = MessageStore::in_memory()?;
        let calling: i64 = store.connection.query_row(
            "SELECT count(*) FROM main.sqlite_schema WHERE sql LIKE '%arabic(%'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(calling, 0);
        Ok(())
    }
}
