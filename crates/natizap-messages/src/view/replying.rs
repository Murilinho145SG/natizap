//! Choosing the message to reply to from the keyboard, as in Telegram:
//! Ctrl+Up steps back from the latest message, Ctrl+Down forward again,
//! the list following and lighting each one up.

use gpui::{Context, SharedString};

use super::ConversationView;
use crate::items::{Body, Bubble, Item};
use crate::keys::{ReplyEarlier, ReplyLater};

impl ConversationView {
    pub(super) fn reply_earlier(&mut self, _: &ReplyEarlier, cx: &mut Context<Self>) {
        self.step_reply(true, cx);
    }

    pub(super) fn reply_later(&mut self, _: &ReplyLater, cx: &mut Context<Self>) {
        self.step_reply(false, cx);
    }

    /// Makes the reply go to the message before (`earlier`) or after the
    /// one replied to now; past the latest, no reply is left.
    fn step_reply(&mut self, earlier: bool, cx: &mut Context<Self>) {
        let current = self
            .replying
            .as_ref()
            .map(|replying| replying.reply.id.clone());
        let next = {
            let log = self.log.read(cx);
            let repliable: Vec<&Bubble> = log
                .items()
                .iter()
                .filter_map(|item| match item {
                    Item::Bubble(bubble) if repliable(bubble) => Some(bubble.as_ref()),
                    _ => None,
                })
                .collect();
            step(&repliable, current.as_deref(), earlier).cloned()
        };
        match next {
            Some(bubble) => {
                let id: SharedString = bubble.id.clone();
                self.reply_to(&bubble, cx);
                self.go_to_message(&id, cx);
            }
            None if !earlier => {
                self.replying = None;
                cx.notify();
            }
            None => {}
        }
    }
}

/// Whether a reply can quote `bubble`: deleted messages and calls cannot.
fn repliable(bubble: &Bubble) -> bool {
    matches!(bubble.body, Body::Content { .. })
}

/// The message before (`earlier`) or after `current` among `bubbles`,
/// oldest first; with no reply yet, stepping back takes the latest.
fn step<'a>(bubbles: &[&'a Bubble], current: Option<&str>, earlier: bool) -> Option<&'a Bubble> {
    let at = current.and_then(|id| bubbles.iter().position(|bubble| bubble.reply.id == id));
    let index = match (at, earlier) {
        (None, true) => bubbles.len().checked_sub(1),
        (None, false) => None,
        (Some(at), true) => at.checked_sub(1).or(Some(at)),
        (Some(at), false) => Some(at + 1),
    }?;
    bubbles.get(index).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{chat_items, text_message};

    fn bubbles() -> Vec<Bubble> {
        chat_items(&[
            text_message("1", 1_000, false, "a"),
            text_message("2", 1_060, true, "b"),
            text_message("3", 1_120, false, "c"),
        ])
        .into_iter()
        .filter_map(|item| match item {
            Item::Bubble(bubble) => Some(*bubble),
            Item::Day(_) => None,
        })
        .collect()
    }

    fn id(bubble: Option<&Bubble>) -> Option<&str> {
        bubble.map(|bubble| bubble.reply.id.as_str())
    }

    #[test]
    fn steps_back_from_the_latest_and_stops_at_the_first() {
        let owned = bubbles();
        let all: Vec<&Bubble> = owned.iter().collect();
        assert_eq!(id(step(&all, None, true)), Some("3"));
        assert_eq!(id(step(&all, Some("3"), true)), Some("2"));
        assert_eq!(id(step(&all, Some("1"), true)), Some("1"));
    }

    #[test]
    fn steps_forward_until_past_the_latest() {
        let owned = bubbles();
        let all: Vec<&Bubble> = owned.iter().collect();
        assert_eq!(id(step(&all, Some("2"), false)), Some("3"));
        assert_eq!(id(step(&all, Some("3"), false)), None);
        assert_eq!(id(step(&all, None, false)), None);
    }
}
