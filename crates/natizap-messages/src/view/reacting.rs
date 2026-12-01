//! Reacting to a message: its quick reactions and the full emoji picker.

use gpui::prelude::*;
use gpui::{Context, Pixels, Point, SharedString, anchored, deferred, div, px};
use natizap_ui::theme::ActiveTheme as _;

use super::{ConversationView, tray};
use crate::items::Bubble;

impl ConversationView {
    /// Opens the full emoji picker at `position` to react to message `id`.
    pub(crate) fn open_reaction_picker(
        &mut self,
        id: SharedString,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.close_popups(cx);
        self.reaction_picker = Some((id, position));
        cx.notify();
    }

    pub(super) fn reaction_picker(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let theme = *cx.theme();
        let (_, position) = self.reaction_picker.as_ref()?;
        let view = cx.weak_entity();
        Some(
            deferred(
                anchored()
                    .position(*position)
                    .snap_to_window_with_margin(px(8.0))
                    .child(
                        div()
                            .occlude()
                            .on_mouse_down_out(move |_, _, cx| {
                                let _ = view.update(cx, ConversationView::close_popups);
                            })
                            .h(px(crate::emoji::HEIGHT))
                            .map(|tray| tray::frame(tray, theme))
                            .child(self.reaction_emojis.clone()),
                    ),
            )
            .with_priority(1),
        )
    }

    /// Opens or closes the quick reactions of the bubble `id`.
    pub(crate) fn toggle_reactions(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        self.reacting = if self.reacting.as_ref() == Some(id) {
            None
        } else {
            Some(id.clone())
        };
        cx.notify();
    }

    /// Reacts to `bubble` with `emoji`; reacting again with the same emoji
    /// takes the reaction back.
    pub(crate) fn react(&mut self, bubble: &Bubble, emoji: &str, cx: &mut Context<Self>) {
        let emoji = (bubble.my_reaction.as_deref() != Some(emoji)).then(|| emoji.to_owned());
        let (id, sender) = (bubble.reply.id.clone(), bubble.reply.sender.clone());
        self.log
            .update(cx, |log, cx| log.react(id, sender, emoji, cx));
        self.reacting = None;
        cx.notify();
    }
}
