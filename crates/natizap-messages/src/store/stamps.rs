//! WhatsApp's time for the messages sent from this computer, whose own
//! clock may be off.

use std::collections::VecDeque;

use rusqlite::{Transaction, params};

/// How many times wait for their message. Reactions, edits and the like are
/// acknowledged too and never claim theirs, so the oldest are let go.
const WAITING: usize = 64;

/// The times WhatsApp gave before the message they are for was known by
/// WhatsApp's id: its answer and the end of the sending race each other.
#[derive(Debug, Default)]
pub(super) struct Stamps {
    waiting: VecDeque<(String, i64)>,
}

impl Stamps {
    /// Files message `id` as sent at `at`, now or once it is known.
    pub(super) fn stamp(
        &mut self,
        tx: &Transaction<'_>,
        id: &str,
        at: i64,
    ) -> rusqlite::Result<()> {
        if !set(tx, id, at)? {
            if self.waiting.len() == WAITING {
                self.waiting.pop_front();
            }
            self.waiting.push_back((id.to_owned(), at));
        }
        Ok(())
    }

    /// Gives message `id`, which just got its id, the time waiting for it.
    pub(super) fn claim(&mut self, tx: &Transaction<'_>, id: &str) -> rusqlite::Result<()> {
        let found = self.waiting.iter().position(|(waiting, _)| waiting == id);
        if let Some((id, at)) = found.and_then(|index| self.waiting.remove(index)) {
            set(tx, &id, at)?;
        }
        Ok(())
    }
}

/// Whether there was a message `id` to give the time to.
fn set(tx: &Transaction<'_>, id: &str, at: i64) -> rusqlite::Result<bool> {
    let changed = tx
        .prepare_cached("UPDATE messages SET sent_at = ?2 WHERE id = ?1 AND from_me = 1")?
        .execute(params![id, at])?;
    Ok(changed > 0)
}

#[cfg(test)]
mod tests {
    use natizap_protocol::ChatId;

    use super::super::MessageStore;
    use super::super::tests::{ids, message};
    use crate::message::{Delivery, MessageChange};

    #[test]
    fn a_sent_message_takes_whatsapps_time_whichever_comes_first() -> rusqlite::Result<()> {
        let chat = ChatId::new("ana@lid");
        let accepted = MessageChange::Accepted {
            chat: chat.clone(),
            local_id: "local-1".into(),
            id: "mine".into(),
            media: None,
            sound: None,
            secret: None,
        };
        let stamped = MessageChange::Stamped {
            id: "mine".into(),
            at: 100,
        };
        for answers in [
            [accepted.clone(), stamped.clone()],
            [stamped.clone(), accepted.clone()],
        ] {
            let mut store = MessageStore::in_memory()?;
            // This computer's clock runs a minute fast.
            let mut sending = message("ana@lid", "local-1", 160, "first");
            sending.from_me = true;
            sending.delivery = Delivery::Sending;
            store.apply(&[MessageChange::Sending(sending)])?;
            store.apply(&answers)?;
            store.apply(&[MessageChange::Received(message(
                "ana@lid", "theirs", 110, "second",
            ))])?;
            let kept = store.latest(std::slice::from_ref(&chat), 10)?;
            assert_eq!(ids(&kept), ["mine", "theirs"]);
            assert_eq!(kept[0].sent_at, 100);
        }
        Ok(())
    }
}
