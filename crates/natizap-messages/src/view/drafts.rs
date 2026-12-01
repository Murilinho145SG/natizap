//! What was being written in each chat, kept while other chats are open,
//! as on the phone.

use std::collections::HashMap;

use gpui::{Context, SharedString, Window};

use super::ConversationView;

/// The unsent text of each chat left with some in its composer.
#[derive(Debug, Default)]
pub(super) struct Drafts(HashMap<SharedString, String>);

impl Drafts {
    /// Keeps `text` as `chat`'s draft, or forgets it when blank.
    fn keep(&mut self, chat: SharedString, text: &str) {
        if text.trim().is_empty() {
            self.0.remove(&chat);
        } else {
            self.0.insert(chat, text.to_owned());
        }
    }

    /// `chat`'s draft, no longer kept: it is back in the composer.
    fn take(&mut self, chat: &str) -> Option<String> {
        self.0.remove(chat)
    }
}

impl ConversationView {
    /// Moves the composer from chat `left` to chat `opened`: what was
    /// written in `left` stays as its draft, and `opened`'s draft comes
    /// back. An edit under way is not a draft: it ends with the chat.
    pub(super) fn swap_drafts(
        &mut self,
        left: Option<SharedString>,
        opened: Option<&SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was_editing = self.editing.end();
        if let Some(left) = left
            && !was_editing
        {
            let text = self.composer.read(cx).text().to_owned();
            self.drafts.keep(left, &text);
        }
        let draft = opened.and_then(|opened| self.drafts.take(opened));
        self.composer.update(cx, |composer, cx| {
            composer.clear(window, cx);
            if let Some(draft) = draft {
                composer.insert(&draft, window, cx);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::Drafts;

    #[test]
    fn a_draft_comes_back_once_and_blank_text_is_none() {
        let mut drafts = Drafts::default();
        drafts.keep("a".into(), "see you at");
        drafts.keep("b".into(), "   ");
        assert_eq!(drafts.take("a").as_deref(), Some("see you at"));
        assert_eq!(drafts.take("a"), None);
        assert_eq!(drafts.take("b"), None);
    }
}
