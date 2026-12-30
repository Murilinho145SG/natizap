//! Reacting to a message: its quick reactions and the full emoji picker.

use gpui::prelude::*;
use gpui::{
    Context, Entity, Focusable as _, Pixels, Point, SharedString, Window, anchored, deferred, div,
    px,
};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{EMOJI_PICKER_HEIGHT, EmojiPicked, EmojiPicker};

use super::{ConversationView, tray};
use crate::items::Bubble;

impl ConversationView {
    /// The composer's emoji picker, which types into it, and the full
    /// picker reactions open, which reacts with what is picked.
    pub(super) fn emoji_pickers(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<EmojiPicker>, Entity<EmojiPicker>) {
        let emoji_picker = cx.new(|_| EmojiPicker::new());
        let reaction_emojis = cx.new(|_| EmojiPicker::new());
        cx.subscribe(&reaction_emojis, |this, _, EmojiPicked(emoji), cx| {
            let Some((id, _)) = this.reaction_picker.take() else {
                return;
            };
            if let Some(bubble) = this.bubble(&id, cx) {
                this.react(&bubble, emoji, cx);
            }
            cx.notify();
        })
        .detach();
        cx.subscribe_in(
            &emoji_picker,
            window,
            |this, _, EmojiPicked(emoji), window, cx| {
                // Keep typing where the emoji went.
                this.composer.update(cx, |input, cx| {
                    input.insert(emoji, window, cx);
                    window.focus(&input.focus_handle(cx), cx);
                });
            },
        )
        .detach();
        (emoji_picker, reaction_emojis)
    }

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
                            .h(px(EMOJI_PICKER_HEIGHT))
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
            .update(cx, |log, cx| log.react(self.pane, id, sender, emoji, cx));
        self.reacting = None;
        cx.notify();
    }
}
