//! Finding messages by their text, in one chat or in every chat, through
//! the trigram index (`messages_fts`).

use natizap_protocol::ChatId;
use rusqlite::functions::{Context, FunctionFlags};
use rusqlite::types::Value;
use rusqlite::{Connection, params_from_iter};

use super::{MessageStore, message_from_row};
use crate::message::Message;
use crate::text_search::{Case, Kind, folded, loosened, needs_loosening};

/// The fewest characters the trigram index can look up; shorter queries
/// read the chat's messages one by one.
const TRIGRAM: usize = 3;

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
            // The index matches letters exactly, and Arabic is written with
            // or without its marks: every message is read loosened instead.
            let loose = loosened(query);
            values.extend([Value::from(loose.clone()), Value::from(loose)]);
            (
                "messages",
                "(instr(loosened(messages.text), ?) > 0
                  OR instr(loosened(messages.media_name), ?) > 0)"
                    .to_owned(),
            )
        } else if query.chars().count() >= TRIGRAM {
            // A quoted FTS5 string: the query as one run of characters.
            values.push(Value::from(format!("\"{}\"", query.replace('"', "\"\""))));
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

/// Lets the store's SQL loosen text as search compares it
/// (`loosened(text)`, NULL for NULL).
pub(super) fn define_loosened(connection: &Connection) -> rusqlite::Result<()> {
    connection.create_scalar_function(
        "loosened",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |context: &Context<'_>| Ok(context.get::<Option<String>>(0)?.as_deref().map(loosened)),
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
}
