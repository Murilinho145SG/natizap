//! What shows beside and under a bubble: the reply and react buttons
//! under the pointer, the quick reactions, and the reactions it got.

use gpui::prelude::*;
use gpui::{App, Div, SharedString, Stateful, WeakEntity, div, px, rgb};
use natizap_ui::theme::Theme;
use natizap_ui::{Button, ButtonSize, ButtonVariant, Icon, Tr as _};

use super::QUICK_REACTIONS;
use crate::items::Bubble;
use crate::view::ConversationView;

/// React, reply and forward buttons, shown while the pointer is over the
/// bubble; forward only for what the message menu would forward.
pub(super) fn hover_actions(bubble: &Bubble, view: &WeakEntity<ConversationView>, cx: &App) -> Div {
    // Only this computer still has it: there is nothing to answer.
    if bubble.kept.revoked {
        return div();
    }
    div()
        .flex()
        .invisible()
        .group_hover("bubble", Styled::visible)
        .child(
            hover_button("react", Icon::Emoji, cx.tr("React")).on_click({
                let (view, id) = (view.clone(), bubble.id.clone());
                move |_, _, cx| {
                    let _ = view.update(cx, |view, cx| view.toggle_reactions(&id, cx));
                }
            }),
        )
        .child(
            hover_button("reply", Icon::Reply, cx.tr("Reply")).on_click({
                let (view, bubble) = (view.clone(), bubble.clone());
                move |_, _, cx| reply_to(&view, &bubble, cx)
            }),
        )
        .when(bubble.forwardable(), |actions| {
            actions.child(
                hover_button("forward", Icon::Forward, cx.tr("Forward")).on_click({
                    let (view, bubble) = (view.clone(), bubble.clone());
                    move |_, _, cx| {
                        let _ = view.update(cx, |view, cx| view.forward(&bubble, cx));
                    }
                }),
            )
        })
}

fn hover_button(id: &'static str, icon: Icon, name: &'static str) -> Button {
    Button::new(id)
        .icon(icon)
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::Small)
        .round()
        .tooltip(name)
}

/// The quick reaction strip; this account's current reaction is
/// highlighted and picking it again takes it back.
pub(super) fn quick_reactions(
    bubble: &Bubble,
    view: &WeakEntity<ConversationView>,
    theme: Theme,
    cx: &App,
) -> Stateful<Div> {
    div()
        .id("quick-reactions")
        .on_mouse_down_out({
            let view = view.clone();
            move |_, _, cx| {
                let _ = view.update(cx, ConversationView::close_popups);
            }
        })
        .flex()
        .gap_0p5()
        .p_0p5()
        .rounded(theme.capsule())
        .bg(rgb(theme.panel))
        .map(|surface| theme.glass(surface))
        .children(QUICK_REACTIONS.iter().map(|&emoji| {
            let mine = bubble.my_reaction.as_deref() == Some(emoji);
            div()
                .id(emoji)
                .size(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme.capsule())
                .cursor_pointer()
                .when(mine, |button| button.bg(rgb(theme.raised)))
                .hover(|style| style.bg(rgb(theme.raised)))
                .on_click({
                    let (view, bubble) = (view.clone(), bubble.clone());
                    move |_, _, cx| {
                        let _ = view.update(cx, |view, cx| view.react(&bubble, emoji, cx));
                    }
                })
                .text_size(px(20.0))
                .child(emoji)
        }))
        // Any other emoji, from the full picker, as on the phone.
        .child(
            Button::new("more-reactions")
                .icon(Icon::Plus)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Small)
                .round()
                .tooltip(cx.tr("More reactions"))
                .on_click({
                    let (view, id) = (view.clone(), bubble.id.clone());
                    move |event, _, cx| {
                        let position = event.position();
                        let _ = view.update(cx, |view, cx| {
                            view.open_reaction_picker(id.clone(), position, cx);
                        });
                    }
                }),
        )
}

/// The reactions a bubble got, by emoji; a click shows who reacted, or, while
/// `choosing` messages, falls to the message under them.
pub(super) fn reaction_chips(
    bubble: &Bubble,
    view: &WeakEntity<ConversationView>,
    choosing: bool,
    theme: Theme,
) -> Div {
    div()
        .flex()
        .gap_1()
        .children(bubble.reactions.iter().map(|chip| {
            let count = chip.by.len();
            div()
                .id(SharedString::from(format!("reaction-{}", chip.emoji)))
                .flex()
                .items_center()
                .gap_1()
                .px_1p5()
                .rounded(theme.capsule())
                .bg(rgb(theme.panel))
                .border_1()
                .border_color(rgb(theme.line))
                .text_size(px(13.0))
                .child(chip.emoji.clone())
                .when(count > 1, |chip_view| {
                    chip_view.child(div().text_color(rgb(theme.muted)).child(count.to_string()))
                })
                .when(!choosing, |chip_view| {
                    let (view, id) = (view.clone(), bubble.id.clone());
                    let emoji = chip.emoji.clone();
                    chip_view
                        .cursor_pointer()
                        .hover(|chip| chip.bg(rgb(theme.raised)))
                        .on_click(move |event, _, cx| {
                            let (id, emoji) = (id.clone(), emoji.clone());
                            let _ = view.update(cx, |view, cx| {
                                view.show_reactions(id, Some(emoji), event.position(), cx);
                            });
                        })
                })
        }))
}

fn reply_to(view: &WeakEntity<ConversationView>, bubble: &Bubble, cx: &mut App) {
    // The view is gone only while the window closes.
    let _ = view.update(cx, |view, cx| view.reply_to(bubble, cx));
}
