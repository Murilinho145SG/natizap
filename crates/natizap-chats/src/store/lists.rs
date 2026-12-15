//! The phone's chat lists, kept so they show before the connection is up.

use rusqlite::params;

use natizap_protocol::{ChatId, PhoneList};

use super::ChatStore;

impl ChatStore {
    /// The lists kept, in the phone's order.
    pub(crate) fn lists(&self) -> rusqlite::Result<Vec<PhoneList>> {
        let mut lists = self
            .connection
            .prepare("SELECT id, name FROM lists ORDER BY position")?
            .query_map([], |row| {
                Ok(PhoneList {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    chats: Vec::new(),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut members = self
            .connection
            .prepare("SELECT chat FROM list_chats WHERE list = ?1 ORDER BY rowid")?;
        for list in &mut lists {
            list.chats = members
                .query_map(params![list.id], |row| {
                    Ok(ChatId::new(&row.get::<_, String>(0)?))
                })?
                .collect::<rusqlite::Result<_>>()?;
        }
        Ok(lists)
    }

    /// Keeps `lists` in place of those kept before.
    pub(crate) fn save_lists(&mut self, lists: &[PhoneList]) -> rusqlite::Result<()> {
        let tx = self.connection.transaction()?;
        tx.execute_batch("DELETE FROM lists; DELETE FROM list_chats;")?;
        {
            let mut list_row = tx
                .prepare("INSERT OR REPLACE INTO lists (id, name, position) VALUES (?1, ?2, ?3)")?;
            let mut chat_row =
                tx.prepare("INSERT OR IGNORE INTO list_chats (list, chat) VALUES (?1, ?2)")?;
            for (position, list) in (0_i64..).zip(lists) {
                list_row.execute(params![list.id, list.name, position])?;
                for chat in &list.chats {
                    chat_row.execute(params![list.id, chat.as_str()])?;
                }
            }
        }
        tx.commit()
    }
}

#[cfg(test)]
mod tests {
    use natizap_protocol::{ChatId, PhoneList};

    use crate::store::ChatStore;

    fn list(id: &str, name: &str, chats: &[&str]) -> PhoneList {
        PhoneList {
            id: id.to_owned(),
            name: name.to_owned(),
            chats: chats.iter().map(|chat| ChatId::new(chat)).collect(),
        }
    }

    #[test]
    fn keeps_the_lists_in_order_and_replaces_them_whole() -> rusqlite::Result<()> {
        let mut store = ChatStore::in_memory()?;
        let first = [
            list("9", "Work", &["1@lid", "2@lid"]),
            list("2", "Family", &["3@lid"]),
        ];
        store.save_lists(&first)?;
        assert_eq!(store.lists()?, first);

        let then = [list("2", "Family", &[])];
        store.save_lists(&then)?;
        assert_eq!(store.lists()?, then);

        store.clear()?;
        assert_eq!(store.lists()?, []);
        Ok(())
    }
}
