//! The tags members of a group set for themselves.

use std::collections::HashMap;

use natizap_protocol::{ChatId, MemberTag};
use rusqlite::{Transaction, params, params_from_iter};

use super::MessageStore;
use crate::message::Tagged;

/// Keeps `tags` of group `chat`. A cleared one stays, empty, so that an
/// older one coming late does not bring it back.
pub(super) fn keep(tx: &Transaction<'_>, chat: &ChatId, tags: &[Tagged]) -> rusqlite::Result<()> {
    let mut keeping = tx.prepare_cached(
        "INSERT INTO member_tags (chat, person, tag, set_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (chat, person) DO UPDATE SET tag = excluded.tag, set_at = excluded.set_at
         WHERE excluded.set_at >= member_tags.set_at",
    )?;
    for tagged in tags {
        for person in &tagged.person {
            keeping.execute(params![
                chat.as_str(),
                person.as_str(),
                tagged.tag.text,
                tagged.tag.set_at
            ])?;
        }
    }
    Ok(())
}

impl MessageStore {
    /// The tags of the members of the group known by `chats`, by every
    /// address each was told under, cleared ones among them.
    pub(crate) fn member_tags(
        &self,
        chats: &[ChatId],
    ) -> rusqlite::Result<HashMap<ChatId, MemberTag>> {
        let marks = vec!["?"; chats.len()].join(", ");
        self.connection
            .prepare(&format!(
                "SELECT person, tag, set_at FROM member_tags WHERE chat IN ({marks})
                 ORDER BY set_at"
            ))?
            .query_map(params_from_iter(chats.iter().map(ChatId::as_str)), |row| {
                Ok((
                    ChatId::new(&row.get::<_, String>(0)?),
                    MemberTag {
                        text: row.get(1)?,
                        set_at: row.get(2)?,
                    },
                ))
            })?
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use natizap_protocol::{ChatId, MemberTag};

    use crate::message::{MessageChange, Tagged};
    use crate::store::MessageStore;

    #[test]
    fn the_newest_tag_wins_whatever_order_they_come_in() -> rusqlite::Result<()> {
        let mut store = MessageStore::in_memory()?;
        let (group, person) = (ChatId::new("1@g.us"), ChatId::new("5@lid"));
        let tagged = |text: &str, set_at| MessageChange::Tagged {
            chat: group.clone(),
            tags: vec![Tagged {
                person: vec![person.clone()],
                tag: MemberTag {
                    text: text.into(),
                    set_at,
                },
            }],
        };
        let shown = |store: &MessageStore| {
            store
                .member_tags(std::slice::from_ref(&group))
                .map(|tags| tags.get(&person).map(|tag| tag.text.clone()))
        };
        store.apply(&[tagged("Tesoureira", 20), tagged("Síndica", 10)])?;
        assert_eq!(shown(&store)?.as_deref(), Some("Tesoureira"));
        store.apply(&[tagged("", 30), tagged("Tesoureira", 20)])?;
        assert_eq!(shown(&store)?.as_deref(), Some(""));
        Ok(())
    }
}
