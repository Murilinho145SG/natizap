//! What was being written in each chat, kept while other chats are open,
//! as on the phone.

use std::collections::HashMap;

use gpui::{Context, Entity, SharedString, Window};
use natizap_protocol::ChatId;

use super::ConversationView;
use crate::log::MessageLog;

/// What was written and not sent changed, by chat: the chat list shows
/// it in place of their last message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftsChanged(pub HashMap<ChatId, SharedString>);

/// The unsent text of each chat left with some in its composer.
#[derive(Debug, Default)]
pub(super) struct Drafts(HashMap<SharedString, String>);

impl Drafts {
    /// Keeps `text` as `chat`'s draft, or forgets it when blank. Returns
    /// the draft kept, if any.
    fn keep(&mut self, chat: SharedString, text: &str) -> Option<String> {
        if text.trim().is_empty() {
            self.0.remove(&chat);
            None
        } else {
            self.0.insert(chat, text.to_owned());
            Some(text.to_owned())
        }
    }

    /// Every draft, by chat.
    fn by_chat(&self) -> HashMap<ChatId, SharedString> {
        self.0
            .iter()
            .map(|(chat, text)| (ChatId::new(chat), text.clone().into()))
            .collect()
    }

    /// `chat`'s draft, no longer kept: it is back in the composer.
    fn take(&mut self, chat: &str) -> Option<String> {
        self.0.remove(chat)
    }
}

impl ConversationView {
    /// Brings back the drafts kept from before natizap last closed.
    pub(super) fn restore_drafts(log: &Entity<MessageLog>, cx: &mut Context<Self>) {
        let kept = log.read(cx).kept_drafts(cx);
        cx.spawn(async move |this, cx| {
            let kept = kept.await;
            let _ = this.update(cx, |this, cx| {
                for (chat, text) in kept {
                    // Something written since it opened wins.
                    this.drafts.0.entry(chat.into()).or_insert(text);
                }
                cx.emit(DraftsChanged(this.drafts.by_chat()));
            });
        })
        .detach();
    }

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
            let kept = self.drafts.keep(left.clone(), &text);
            self.log.read(cx).keep_draft(&left, kept);
        }
        let draft = opened.and_then(|opened| self.drafts.take(opened));
        cx.emit(DraftsChanged(self.drafts.by_chat()));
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
