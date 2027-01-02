//! Pinned messages: the bar under the header, which goes through them as
//! it is clicked, and pinning a message for a while.

use gpui::prelude::*;
use gpui::{App, Context, Div, Stateful, WeakEntity, div, px, rgb, svg};
use natizap_protocol::PinFor;
use natizap_ui::Tr as _;
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{AlertDialog, ButtonVariant, Icon, Menu, is_right_to_left};

use super::ConversationView;
use super::header::PINNED_HEIGHT;
use super::message_menu::MessagePopup;
use crate::items::Bubble;
use crate::log::Pinned;

/// How many messages a chat keeps pinned. `WhatsApp` is raising it from
/// three to four, phone by phone. Going by three would unpin, for everyone,
/// a message that still had its place on the phones that take four.
const MOST_PINS: usize = 4;

impl ConversationView {
    /// Pins `bubble` for everyone for `pin`, in the place of the oldest pin
    /// when the chat has as many as it may.
    fn pin(&mut self, bubble: &Bubble, pin: PinFor, cx: &mut Context<Self>) {
        let pane = self.pane;
        self.log.update(cx, |log, cx| {
            let given_up = replaced(log.pinned(pane), &bubble.id).cloned();
            if let Some(old) = given_up {
                let (id, sender) = (old.id.to_string(), old.sender.as_ref());
                log.set_pinned(pane, id, old.from_me, sender, None, cx);
            }
            let (id, sender) = (bubble.id.to_string(), bubble.participant.as_ref());
            log.set_pinned(pane, id, bubble.from_me, sender, Some(pin), cx);
        });
    }

    /// How long to pin for: 24 hours, 7 days or 30 days, as on the phone.
    pub(super) fn pin_dialog(&self, bubble: &Bubble, cx: &mut Context<Self>) -> AlertDialog {
        let view = cx.weak_entity();
        let close = {
            let view = view.clone();
            move |_: &mut gpui::Window, cx: &mut App| {
                let _ = view.update(cx, ConversationView::close_message_popup);
            }
        };
        let full = replaced(self.log.read(cx).pinned(self.pane), &bubble.id).is_some();
        let mut dialog = AlertDialog::new(cx.tr("Choose how long your pin lasts"), close.clone())
            .description(cx.tr(if full {
                "This chat already has as many pinned messages as WhatsApp allows: the oldest pin gives its place to this one."
            } else {
                "You can unpin at any time."
            }))
            .action(cx.tr("Cancel"), ButtonVariant::Ghost, close);
        for pin in PinFor::ALL {
            let (view, bubble) = (view.clone(), bubble.clone());
            dialog = dialog.action(
                cx.tr(pin.label()),
                ButtonVariant::Secondary,
                move |_, cx| {
                    let _ = view.update(cx, |view, cx| {
                        view.close_message_popup(cx);
                        view.pin(&bubble, pin, cx);
                    });
                },
            );
        }
        dialog
    }

    /// The pinned messages under the header, one at a time: a click goes to
    /// the one shown, however far back, and brings the next.
    pub(super) fn pinned_bar(
        &self,
        pinned: &[Pinned],
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let theme = *cx.theme();
        let shown = self
            .pin_shown
            .as_ref()
            .and_then(|id| pinned.iter().position(|pinned| pinned.id == *id))
            .unwrap_or(0);
        let message = pinned.get(shown)?.clone();
        let next = pinned[(shown + 1) % pinned.len()].id.clone();
        let text = message.text.read(|text| cx.tr(text));
        let several = pinned.len() > 1;
        let bar = div()
            .id("pinned")
            .h(px(PINNED_HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .gap_3()
            .mx_3()
            .px_4()
            .rounded(theme.capsule())
            .bg(theme.glass_fill())
            .map(|bar| theme.glass(bar))
            .text_size(px(13.5))
            .cursor_pointer()
            .hover(|bar| bar.bg(rgb(theme.raised)))
            .on_click(cx.listener(move |this, _, _, cx| {
                let Some(chat) = this.log.read(cx).open_chat(this.pane) else {
                    return;
                };
                let chats = chat.addresses.clone();
                this.pin_shown = Some(next.clone());
                this.go_to(message.id.clone(), message.sent_at, chats, cx);
            }))
            .when(several, |bar| {
                bar.child(place_among(shown, pinned.len(), theme))
            })
            .child(
                svg()
                    .path(Icon::Pin.path())
                    .size(px(15.0))
                    .flex_none()
                    .text_color(rgb(theme.muted)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(is_right_to_left(&text), Styled::text_right)
                    .text_color(rgb(theme.text))
                    .child(text),
            )
            .when(several, |bar| {
                bar.child(
                    div()
                        .flex_none()
                        .text_size(px(12.5))
                        .text_color(rgb(theme.muted))
                        .child(format!("{}/{}", shown + 1, pinned.len())),
                )
            });
        Some(bar)
    }
}

/// The pin that gives its place to the message `id`: the oldest, unless
/// there is room or that message is pinned already.
fn replaced<'a>(pinned: &'a [Pinned], id: &str) -> Option<&'a Pinned> {
    let again = pinned.iter().any(|pinned| pinned.id.as_ref() == id);
    pinned
        .last()
        .filter(|_| pinned.len() >= MOST_PINS && !again)
}

/// A mark for each of `count` pinned messages, the one `shown` lit.
fn place_among(shown: usize, count: usize, theme: Theme) -> Div {
    div()
        .flex_none()
        .w(px(3.0))
        .h(px(PINNED_HEIGHT - 16.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .children((0..count).map(|index| {
            div()
                .flex_1()
                .rounded_full()
                .bg(rgb(theme.accent))
                .when(index != shown, |mark| {
                    mark.bg(rgb(theme.muted)).opacity(0.5)
                })
        }))
}

/// Pin asks for how long; unpin is immediate.
pub(super) fn with_pin(
    menu: Menu,
    bubble: &Bubble,
    pinned: bool,
    view: &WeakEntity<ConversationView>,
    cx: &App,
) -> Menu {
    let (view, bubble) = (view.clone(), bubble.clone());
    menu.action(
        Icon::Pin,
        cx.tr(if pinned { "Unpin" } else { "Pin" }),
        move |_, cx| {
            let _ = view.update(cx, |view, cx| {
                if pinned {
                    view.close_message_popup(cx);
                    let (pane, id) = (view.pane, bubble.id.to_string());
                    view.log.update(cx, |log, cx| {
                        let sender = bubble.participant.as_ref();
                        log.set_pinned(pane, id, bubble.from_me, sender, None, cx);
                    });
                } else {
                    view.message_popup = Some(MessagePopup::Pinning(bubble.id.clone()));
                    cx.notify();
                }
            });
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::Summary;

    fn pins(ids: &[&'static str]) -> Vec<Pinned> {
        ids.iter()
            .map(|id| Pinned {
                id: (*id).into(),
                from_me: true,
                sender: None,
                sent_at: 0,
                text: Summary::plain("plan"),
            })
            .collect()
    }

    #[test]
    fn a_pin_past_the_most_takes_the_oldest_s_place() {
        let replaced =
            |pinned: &[Pinned], id| replaced(pinned, id).map(|pinned| pinned.id.to_string());
        assert_eq!(replaced(&pins(&["d", "c", "b"]), "e"), None, "room left");
        let full = pins(&["d", "c", "b", "a"]);
        assert_eq!(replaced(&full, "e").as_deref(), Some("a"));
        assert_eq!(replaced(&full, "b"), None, "pinned again, for longer");
    }
}
