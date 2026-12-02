//! Writing the open chat out to a folder the user picks.

use gpui::{Context, PathPromptOptions};
use natizap_protocol::ContentKind;
use natizap_ui::Tr as _;
use natizap_ui::theme::ActiveTheme as _;

use super::ConversationView;
use crate::export::Words;

impl ConversationView {
    /// Asks for a folder, writes the open chat there, then shows the page
    /// written in the system's file manager.
    pub(super) fn export_chat(&mut self, cx: &mut Context<Self>) {
        let Some(chat) = self.log.read(cx).open_chat(self.pane).cloned() else {
            return;
        };
        let words = Words {
            you: cx.tr("You"),
            deleted: cx.tr("This message was deleted"),
            kinds: ContentKind::ALL
                .into_iter()
                .map(|kind| (kind, cx.tr(kind.label())))
                .collect(),
            attached: cx.tr("file attached"),
        };
        let theme = *cx.theme();
        let picking = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(cx.tr("Export here").into()),
        });
        cx.spawn(async move |this, cx| {
            let into = match picking.await {
                Ok(Ok(Some(mut paths))) if !paths.is_empty() => paths.swap_remove(0),
                Ok(Ok(_)) | Err(_) => return,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "could not ask where to export a chat");
                    return;
                }
            };
            let Ok(writing) = this.update(cx, |this, cx| {
                this.log.read(cx).export(&chat, into, words, theme, cx)
            }) else {
                return;
            };
            match writing.await {
                Ok(page) => cx.update(|cx| cx.reveal_path(&page)),
                Err(error) => tracing::error!(%error, "could not export a chat"),
            }
        })
        .detach();
    }
}
