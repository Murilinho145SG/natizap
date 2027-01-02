//! The glass over a conversation's top, which its messages scroll under:
//! the header saying who the chat is with, and the bars floating under it.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, Div, FontWeight, Hsla, MouseButton, Pixels, SharedString, Stateful,
    Window, div, px, rgb, svg,
};
use natizap_protocol::ChatId;
use natizap_ui::Tr as _;
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Button, ButtonVariant, Icon, Menu, avatar, verified_seal};

use super::{CallRequested, ConversationView, ProfileRequested};
use crate::log::{OpenChat, Pinned};

/// Height of the header's capsule.
const HEADER_HEIGHT: f32 = 58.0;
/// Height of the find bar, which floats under the header while open.
pub(super) const FIND_HEIGHT: f32 = 44.0;
/// Height of the pinned messages' bar, which floats under the header.
pub(super) const PINNED_HEIGHT: f32 = 40.0;
/// Room above the header, and between the pieces of glass under it.
const GAP: f32 = 6.0;

/// How far down the messages start, so the first clears the glass over
/// them: the header, and the find and pinned bars when they show.
pub(super) fn top_inset(finding: bool, pinned: bool) -> Pixels {
    let mut inset = GAP + HEADER_HEIGHT + GAP;
    if finding {
        inset += FIND_HEIGHT + GAP;
    }
    if pinned {
        inset += PINNED_HEIGHT + GAP;
    }
    px(inset)
}

impl ConversationView {
    /// `messages` scrolling under the glass floating over their top: the
    /// `header`, then the find bar, the `pinned` messages and the summary.
    pub(super) fn under_glass(
        &self,
        header: Stateful<Div>,
        messages: impl IntoElement,
        pinned: &[Pinned],
        cx: &mut Context<Self>,
    ) -> Div {
        let glass = [
            Some(header.into_any_element()),
            self.find_bar(cx).map(IntoElement::into_any_element),
            self.pinned_bar(pinned, cx)
                .map(IntoElement::into_any_element),
            self.summary_card(cx).map(IntoElement::into_any_element),
        ];
        div()
            .flex_1()
            .min_h_0()
            .relative()
            .flex()
            .flex_col()
            .child(messages)
            .child(
                div()
                    .absolute()
                    .top(px(GAP))
                    .left_0()
                    .right_0()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    // Clicks on the glass stop there, not reaching the
                    // message under it; the wheel still scrolls them.
                    .children(
                        glass
                            .into_iter()
                            .flatten()
                            .map(|piece| div().block_mouse_except_scroll().child(piece)),
                    ),
            )
    }
}

/// The header alone over a conversation that shows no messages, such as
/// while a file waits to be sent.
pub(super) fn header_alone(header: impl IntoElement) -> Div {
    div().pt(px(GAP)).pb(px(GAP)).child(header)
}

/// The chat's picture, name and, for a person, their number, and the
/// chat's buttons. All of it but the buttons asks for the chat's profile
/// when clicked, and lights up so; with other panes beside, it drags its
/// pane and maximizes or closes it.
pub(super) fn header(
    chat: &OpenChat,
    picture: Option<PathBuf>,
    members: Option<String>,
    presence: Option<String>,
    agent: Option<SharedString>,
    pane_buttons: Option<Div>,
    cx: &mut Context<ConversationView>,
) -> Stateful<Div> {
    let theme = *cx.theme();
    let subtitle = if chat.id.is_group() {
        Some(members.unwrap_or_else(|| cx.tr("Group").to_owned()))
    } else {
        presence.or_else(|| {
            chat.id
                .phone_number()
                .filter(|phone| *phone != chat.title.as_ref())
        })
    };
    div()
        .id("chat-header")
        .h(px(HEADER_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap_2()
        .mx_3()
        .px_1p5()
        .rounded(theme.capsule())
        .bg(theme.glass_fill())
        .map(|header| theme.glass(header))
        .cursor_pointer()
        // As see-through as the glass, or the messages under it would
        // vanish as it lights up.
        .hover(|header| header.bg(Hsla::from(rgb(theme.raised)).opacity(theme.glass_fill().a)))
        .on_click(cx.listener(|this, _, _, cx| this.request_profile(cx)))
        .child(who(chat, picture, subtitle, agent, theme))
        .child(
            div()
                .ml_auto()
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                // A press on a button, or between two, is not one on the
                // bar around them.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                // Channels and broadcast lists cannot be called.
                .when(chat.id.is_conversation(), |buttons| {
                    buttons.children(call_buttons(&chat.id, cx))
                })
                .child(
                    Button::new("chat-search")
                        .icon(Icon::Search)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .tooltip(cx.tr("Search (Ctrl+F)"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_find(window, cx);
                        })),
                )
                .child(
                    Button::new("chat-menu")
                        .icon(Icon::More)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .tooltip(cx.tr("Menu"))
                        .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                            this.chat_menu = Some(event.position());
                            cx.notify();
                        })),
                )
                .children(pane_buttons),
        )
}

/// Who the chat is with: their picture, name and the line under it.
fn who(
    chat: &OpenChat,
    picture: Option<PathBuf>,
    subtitle: Option<String>,
    agent: Option<SharedString>,
    theme: Theme,
) -> Div {
    div()
        // A long name gives way to the buttons.
        .min_w_0()
        .flex()
        .items_center()
        .gap_3()
        .pl_2()
        .pr_4()
        .child(avatar(chat.id.as_str(), &chat.title, picture, px(38.0)))
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_size(px(16.0))
                        // Medium on purpose: at semibold, symbols such as ♥
                        // render monochrome even with the emoji font as
                        // fallback.
                        .font_weight(FontWeight::MEDIUM)
                        .child(div().min_w_0().truncate().child(chat.title.clone()))
                        .when(chat.verified, |title| {
                            title.child(verified_seal(16.0, theme))
                        }),
                )
                .children(subtitle_line(subtitle, agent, theme)),
        )
}

/// The line under the chat's name: what an AI agent does here, which
/// outranks the usual line as someone typing does on the phone, else the
/// group's members or the person's presence or number.
fn subtitle_line(
    subtitle: Option<String>,
    agent: Option<SharedString>,
    theme: Theme,
) -> Option<Div> {
    let line = div().text_size(px(12.5));
    match agent {
        Some(agent) => Some(
            line.flex()
                .items_center()
                .gap_1()
                .text_color(rgb(theme.accent))
                .child(
                    svg()
                        .path(Icon::Agent.path())
                        .size(px(12.0))
                        .flex_none()
                        .text_color(rgb(theme.accent)),
                )
                .child(div().truncate().child(agent)),
        ),
        None => {
            subtitle.map(|subtitle| line.truncate().text_color(rgb(theme.muted)).child(subtitle))
        }
    }
}

/// The buttons that call `peer`, with the camera on and without.
fn call_buttons(peer: &ChatId, cx: &mut Context<ConversationView>) -> [Button; 2] {
    [true, false].map(|video| {
        let peer = peer.clone();
        Button::new(if video {
            "chat-video-call"
        } else {
            "chat-call"
        })
        .icon(if video { Icon::Video } else { Icon::Call })
        .variant(ButtonVariant::Ghost)
        .round()
        .tooltip(cx.tr(if video { "Video call" } else { "Voice call" }))
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.emit(CallRequested {
                peer: peer.clone(),
                video,
            });
        }))
    })
}

/// The user chose to close the open chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatClosed;

/// The user chose to silence the open chat's notifications (`true`) or let
/// them through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MuteRequested(pub bool);

impl ConversationView {
    /// The header's menu, when open: the chat's info, its notifications,
    /// and closing it.
    pub(super) fn chat_menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let position = self.chat_menu?;
        let chat = self.log.read(cx).open_chat(self.pane)?;
        let (muted, group) = (chat.muted, chat.id.is_group());
        let view = cx.weak_entity();
        let act = move |action: fn(&mut ConversationView, &mut Context<ConversationView>)| {
            let view = view.clone();
            move |_: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |this, cx| {
                    this.chat_menu = None;
                    action(this, cx);
                    cx.notify();
                });
            }
        };
        Some(
            Menu::new()
                .action(
                    Icon::Contact,
                    cx.tr(if group { "Group info" } else { "Contact info" }),
                    act(ConversationView::request_profile),
                )
                .action(
                    Icon::Muted,
                    cx.tr(if muted {
                        "Unmute notifications"
                    } else {
                        "Mute notifications"
                    }),
                    act(if muted {
                        |_, cx| cx.emit(MuteRequested(false))
                    } else {
                        |_, cx| cx.emit(MuteRequested(true))
                    }),
                )
                .action(
                    Icon::Summary,
                    cx.tr("Sum up what I missed"),
                    act(ConversationView::sum_up),
                )
                .action(
                    Icon::Download,
                    cx.tr("Export chat"),
                    act(ConversationView::export_chat),
                )
                .separator()
                .action(
                    Icon::Close,
                    cx.tr("Close chat"),
                    act(|_, cx| cx.emit(ChatClosed)),
                )
                .on_dismiss(act(|_, _| {}))
                .at(position),
        )
    }

    /// Asks for the open chat's profile, by its phone-number address when it
    /// has one: WhatsApp answers profile questions about a LID with less,
    /// and a LID shows no number.
    pub(super) fn request_profile(&mut self, cx: &mut Context<Self>) {
        let Some(chat) = self.log.read(cx).open_chat(self.pane) else {
            return;
        };
        let request = ProfileRequested {
            chat: chat
                .addresses
                .iter()
                .find(|address| address.phone_number().is_some())
                .unwrap_or(&chat.id)
                .clone(),
            seen_as: chat.id.clone(),
            title: chat.title.clone(),
            verified: chat.verified,
        };
        cx.emit(request);
    }
}
