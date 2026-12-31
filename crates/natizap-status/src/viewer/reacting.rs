//! Reacting to someone's status: a click leaves the default heart or
//! another emoji, a click on the same one takes it back, and the one left
//! stays lit.

use gpui::prelude::*;
use gpui::{Context, SharedString, anchored, deferred, div, point, px, rgb, rgba};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{
    AlertTone, Button, ButtonVariant, EMOJI_PICKER_HEIGHT, EMOJI_PICKER_WIDTH, EmojiPicked,
    EmojiPicker, Icon, Tr as _, fill,
};

use super::{QUICK, StatusViewer};
use crate::post::Post;

impl StatusViewer {
    /// The reactions offered, the one left lit, and the way to any other.
    pub(super) fn reactions(
        &self,
        post: &Post,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = *cx.theme();
        let left = post.reaction.as_deref();
        // One picked from all the others shows beside those offered.
        let other = left.filter(|left| !QUICK.contains(left));
        let offered = QUICK.into_iter().chain(other).map(|emoji| {
            let (sent, on) = (emoji.to_owned(), left == Some(emoji));
            div()
                .id(SharedString::from(format!("react-{emoji}")))
                .size(px(40.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme.capsule())
                .text_size(px(24.0))
                .cursor_pointer()
                .map(|quick| {
                    if on {
                        quick
                            .bg(rgba((theme.accent << 8) | 0x33))
                            .border_1()
                            .border_color(rgb(theme.accent))
                    } else {
                        quick.hover(|quick| quick.bg(rgba((theme.text << 8) | 0x14)))
                    }
                })
                .on_click(cx.listener(move |this, _, _, cx| this.react(&sent, cx)))
                .child(emoji.to_owned())
        });
        div()
            .relative()
            .flex()
            .items_center()
            .gap_1()
            .children(offered)
            .child(
                Button::new("react-other")
                    .icon(Icon::Plus)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr("Another reaction"))
                    .on_click(cx.listener(|this, _, _, cx| this.open_emoji(cx))),
            )
            .children(self.emoji.clone().map(|picker| {
                deferred(
                    div().absolute().right_0().bottom(px(48.0)).child(
                        anchored()
                            .anchor(gpui::Anchor::BottomRight)
                            .offset(point(px(0.0), px(0.0)))
                            .snap_to_window_with_margin(px(8.0))
                            .child(
                                div()
                                    .occlude()
                                    .w(px(EMOJI_PICKER_WIDTH))
                                    .h(px(EMOJI_PICKER_HEIGHT))
                                    .rounded(theme.corner(12.0))
                                    .overflow_hidden()
                                    .bg(rgb(theme.panel))
                                    .map(|surface| theme.glass(surface))
                                    .on_mouse_down_out(
                                        cx.listener(|this, _, _, cx| this.close_emoji(cx)),
                                    )
                                    .child(picker),
                            ),
                    ),
                )
                .with_priority(3)
            }))
    }

    /// Shows every emoji, holding the post meanwhile.
    fn open_emoji(&mut self, cx: &mut Context<Self>) {
        let picker = cx.new(|_| EmojiPicker::new());
        cx.subscribe(&picker, |this, _, EmojiPicked(emoji), cx| {
            this.close_emoji(cx);
            this.react(emoji, cx);
        })
        .detach();
        self.emoji = Some(picker);
        self.hold(true);
        cx.notify();
    }

    pub(super) fn close_emoji(&mut self, cx: &mut Context<Self>) {
        self.emoji = None;
        self.hold(false);
        cx.notify();
    }

    /// Reacts to the post on screen with `emoji`, or takes it back when it
    /// is the reaction already left.
    fn react(&mut self, emoji: &str, cx: &mut Context<Self>) {
        let Some(post) = self.post(cx) else {
            return;
        };
        let emoji = (post.reaction.as_deref() != Some(emoji)).then(|| emoji.to_owned());
        let reacting = self
            .book
            .update(cx, |book, cx| book.react(&post, emoji, cx));
        cx.spawn(async move |this, cx| {
            let Err(error) = reacting.await else {
                return;
            };
            tracing::warn!(%error, "could not react to a status");
            let _ = this.update(cx, |viewer, cx| {
                let said = fill(
                    cx.tr("Could not react: {error}"),
                    &[("error", &error.to_string())],
                );
                viewer.notice = Some((AlertTone::Error, said.into()));
                cx.notify();
            });
        })
        .detach();
    }
}
