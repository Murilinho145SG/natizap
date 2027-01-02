//! Taking a message back: with undo send on, a message waits a few seconds
//! under a bar saying so before it goes, and Undo puts what was written
//! back in the composer.

use gpui::prelude::*;
use gpui::{Context, Div, Window, div, px, rgb, svg};
use natizap_ui::Tr as _;
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Button, ButtonVariant, Icon};

use super::ConversationView;
use crate::items::one_line;
use crate::log::{MessageLog, Parcel};

impl ConversationView {
    /// Takes the held message back: its text, and what it replies to, into
    /// the composer. A sticker, a GIF or a recording is let go.
    fn undo_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.log.update(cx, MessageLog::take_held) else {
            return;
        };
        // Unless another message is being replied to by now.
        if self.replying.is_none() {
            self.replying = self
                .answered
                .take()
                .filter(|answered| held.reply.as_ref() == Some(&answered.reply));
        }
        if let Parcel::Text { text, .. } = &held.parcel {
            self.composer.update(cx, |composer, cx| {
                composer.clear(window, cx);
                composer.insert(text, window, cx);
            });
        }
        cx.notify();
    }

    /// The bar over the composer while a message waits to go to the open
    /// chat.
    pub(super) fn held_bar(&self, cx: &mut Context<Self>) -> Option<Div> {
        let log = self.log.read(cx);
        let open = &log.open_chat(self.pane)?.id;
        let held = log.held().filter(|held| held.chat == *open)?;
        let held = match &held.parcel {
            Parcel::Text { text, .. } => one_line(text),
            // The same word in every language, as on the GIF itself.
            Parcel::Gif { .. } => "GIF".to_owned(),
            other => cx.tr(other.kind().label()).to_owned(),
        };
        let theme = *cx.theme();
        Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(13.0))
                .child(
                    svg()
                        .path(Icon::Clock.path())
                        .size(px(14.0))
                        .flex_none()
                        .text_color(rgb(theme.accent)),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(theme.accent))
                        .child(cx.tr("Sending")),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(theme.muted))
                        .child(held),
                )
                .child(
                    Button::new("undo-send")
                        .label(cx.tr("Undo"))
                        .variant(ButtonVariant::Ghost)
                        .on_click(cx.listener(|this, _, window, cx| this.undo_send(window, cx))),
                ),
        )
    }
}
