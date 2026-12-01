//! The quick replies the user saved, read once at startup and kept in
//! step with the message store.

use std::path::PathBuf;

use gpui::{AppContext as _, Context, Task};

use super::backlog::read;
use super::{Aside, Input, MessageLog};
use crate::store::{MessageStore, QuickReply};

impl MessageLog {
    /// Reads the quick replies kept from before.
    pub(super) fn load_quick_replies(path: PathBuf, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let kept = cx
                .background_spawn(async move { read(&path, MessageStore::quick_replies) })
                .await;
            let _ = this.update(cx, |log, cx| {
                log.quick_replies = kept;
                cx.notify();
            });
        })
    }

    /// Every quick reply, by word.
    pub(crate) fn quick_replies(&self) -> &[QuickReply] {
        &self.quick_replies
    }

    /// Saves `text` under `word`, replacing what it held, or forgets
    /// `word` when `text` is `None`. A word is kept without its slash and
    /// spaces.
    pub(crate) fn set_quick_reply(
        &mut self,
        word: &str,
        text: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let word: String = word
            .trim_start_matches('/')
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        if word.is_empty() {
            return;
        }
        self.quick_replies.retain(|reply| reply.word != word);
        if let Some(text) = text.clone() {
            let at = self
                .quick_replies
                .partition_point(|reply| reply.word < word);
            self.quick_replies.insert(
                at,
                QuickReply {
                    word: word.clone(),
                    text,
                },
            );
        }
        self.send_input(Input::Aside(Aside::QuickReply(word, text)));
        cx.notify();
    }
}
