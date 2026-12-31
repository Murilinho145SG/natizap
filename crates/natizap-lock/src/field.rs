//! A password typed in: each character shows as a dot, and nothing of it
//! is drawn, copied or kept beyond the field.

use gpui::prelude::*;
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent, Window, div, px, rgb,
};
use natizap_ui::Tr as _;
use natizap_ui::theme::ActiveTheme as _;

/// Enter was pressed in a [`PasswordField`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct PasswordEntered;

/// A field taking a password, one key at a time.
#[derive(Debug)]
pub(crate) struct PasswordField {
    focus: FocusHandle,
    text: String,
    /// Shown while empty, in English.
    placeholder: &'static str,
}

impl EventEmitter<PasswordEntered> for PasswordField {}

impl Focusable for PasswordField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PasswordField {
    pub(crate) fn new(placeholder: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            text: String::new(),
            placeholder,
        }
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn clear(&mut self, cx: &mut Context<Self>) {
        self.text.clear();
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        let handled = match keystroke.key.as_str() {
            "enter" => {
                cx.emit(PasswordEntered);
                true
            }
            "backspace" if modifiers.control || modifiers.alt || modifiers.platform => {
                self.text.clear();
                true
            }
            "backspace" => {
                self.text.pop();
                true
            }
            "v" if modifiers.secondary(cx) => {
                if let Some(pasted) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.text.extend(pasted.chars().filter(|c| !c.is_control()));
                }
                true
            }
            _ if modifiers.control || modifiers.alt || modifiers.platform => false,
            _ => match &keystroke.key_char {
                Some(typed) if !typed.chars().any(char::is_control) => {
                    self.text.push_str(typed);
                    true
                }
                _ => false,
            },
        };
        if handled {
            cx.stop_propagation();
            cx.notify();
        }
    }
}

impl Render for PasswordField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let focused = self.focus.is_focused(window);
        let dots = self.text.chars().count();
        div()
            .id("password-field")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .on_click(cx.listener(|field, _, window, cx| {
                window.focus(&field.focus, cx);
            }))
            .w_full()
            .h(px(40.0))
            .px_3()
            .flex()
            .items_center()
            .gap_0p5()
            .rounded(theme.corner(10.0))
            .bg(rgb(theme.raised))
            .border_1()
            .border_color(rgb(if focused { theme.accent } else { theme.line }))
            .cursor_text()
            .children((0..dots.min(32)).map(|_| {
                div()
                    .flex_none()
                    .size(px(7.0))
                    .mx(px(1.5))
                    .rounded_full()
                    .bg(rgb(theme.text))
            }))
            .when(focused, |field| {
                field.child(
                    div()
                        .flex_none()
                        .w(px(1.5))
                        .h(px(18.0))
                        .ml_0p5()
                        .bg(rgb(theme.accent)),
                )
            })
            // After the caret, as an empty text field shows it.
            .when(dots == 0, |field| {
                field.child(
                    div()
                        .text_size(px(14.0))
                        .text_color(rgb(theme.muted))
                        .child(cx.tr(self.placeholder)),
                )
            })
    }
}
