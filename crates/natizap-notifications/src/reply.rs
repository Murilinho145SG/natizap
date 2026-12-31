//! Answering a notification without opening natizap: its Reply button
//! asks for a small window showing the chat's last lines and a field.
//! System notifications cannot hold a text field on every desktop (GNOME
//! shows none), so the field is natizap's own.

use gpui::prelude::*;
use gpui::{
    Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent, SharedString,
    Window, div, px, rgb,
};
use natizap_protocol::ChatId;
use natizap_ui::theme::{ActiveTheme as _, DISPLAY_FONT, base_font};
use natizap_ui::{Button, Icon, Submitted, TextInput, Tr as _, window_frame};

/// The most lines a chat keeps for its reply window.
pub(crate) const KEPT_LINES: usize = 3;

/// A message as the reply window quotes it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReplyLine {
    /// Who wrote it, in a group.
    pub author: Option<String>,
    /// What it says, in one line.
    pub text: String,
}

/// The user pressed Reply on a chat's notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyRequested {
    /// The chat to answer.
    pub chat: ChatId,
    /// What it is called.
    pub title: SharedString,
    /// Its latest messages the notifications showed, oldest first; none
    /// when they showed no text.
    pub lines: Vec<ReplyLine>,
}

/// The user sent what they typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickReplySent(pub String);

/// The user closed the reply window without sending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuickReplyDismissed;

/// The reply window's content: the chat's last lines and a field.
#[derive(Debug)]
pub struct QuickReply {
    title: SharedString,
    lines: Vec<ReplyLine>,
    input: Entity<TextInput>,
    focus: FocusHandle,
}

impl EventEmitter<QuickReplySent> for QuickReply {}
impl EventEmitter<QuickReplyDismissed> for QuickReply {}

impl QuickReply {
    /// Answers what `asked` is about, the field taking the keyboard.
    pub fn new(asked: &ReplyRequested, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new(cx.tr("Reply"), cx));
        cx.subscribe(&input, |reply, _, _: &Submitted, cx| reply.send(cx))
            .detach();
        window.focus(&input.focus_handle(cx), cx);
        Self {
            title: asked.title.clone(),
            lines: asked.lines.clone(),
            input,
            focus: cx.focus_handle(),
        }
    }

    /// Sends what is typed, unless nothing is.
    fn send(&self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text().trim().to_owned();
        if !text.is_empty() {
            cx.emit(QuickReplySent(text));
        }
    }
}

impl Focusable for QuickReply {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for QuickReply {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let title = div()
            .font_family(DISPLAY_FONT)
            .font_weight(FontWeight::BOLD)
            .text_size(px(15.0))
            .truncate()
            .child(self.title.clone());
        let lines = div()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .px_4()
            .pt_3()
            .flex()
            .flex_col()
            .justify_end()
            .gap_1p5()
            .children(self.lines.iter().map(|line| {
                div()
                    .px_3()
                    .py_1p5()
                    .rounded(theme.corner(8.0))
                    .bg(rgb(theme.raised))
                    .text_size(px(13.5))
                    .line_clamp(2)
                    .children(line.author.clone().map(|author| {
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.accent))
                            .child(author)
                    }))
                    .child(line.text.clone())
            }));
        let field = div()
            .flex_none()
            .p_3()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(38.0))
                    .px_4()
                    .flex()
                    .items_center()
                    .rounded(theme.capsule())
                    .bg(rgb(theme.raised))
                    .text_size(px(14.0))
                    .child(self.input.clone()),
            )
            .child(
                Button::new("quick-reply-send")
                    .icon(Icon::Send)
                    .round()
                    .tooltip("Send")
                    .on_click(cx.listener(|reply, _, _, cx| reply.send(cx))),
            );
        let content = div()
            .size_full()
            .flex()
            .flex_col()
            .child(lines)
            .child(field);
        div()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.emit(QuickReplyDismissed);
                }
            }))
            .font(base_font())
            .text_color(rgb(theme.text))
            .child(window_frame(window, cx, title, content, theme))
    }
}
