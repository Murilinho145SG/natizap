//! The chat settings' section of the settings window: how the conversation
//! shows who is typing, and what draws behind the messages.

use gpui::prelude::*;
use gpui::{Context, Div, Entity, FontWeight, Window, div, px, rgb};
use natizap_ui::Switch;
use natizap_ui::theme::{ActiveTheme as _, Theme};

use crate::log::{Backdrop, MessageLog, TypingLook};

/// Shows and changes how `log`'s conversation shows who is typing.
pub struct ChatSettings {
    log: Entity<MessageLog>,
}

impl std::fmt::Debug for ChatSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatSettings").finish_non_exhaustive()
    }
}

impl ChatSettings {
    /// Shows `log`'s chat settings.
    pub fn new(log: Entity<MessageLog>, cx: &mut Context<Self>) -> Self {
        cx.observe(&log, |_, _, cx| cx.notify()).detach();
        Self { log }
    }
}

impl Render for ChatSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let log = self.log.read(cx);
        let names = log.typing_look() == TypingLook::NamesAndFaces;
        let dots = log.backdrop() == Backdrop::Dots;
        let (typing, backdrop) = (self.log.clone(), self.log.clone());
        div()
            .flex()
            .flex_col()
            .child(heading("Typing", theme))
            .child(setting(
                "Names while typing",
                "Say who is typing beside their pictures",
                Switch::new("typing-names", names).on_toggle(move |on, _, cx| {
                    let look = if on {
                        TypingLook::NamesAndFaces
                    } else {
                        TypingLook::FacesOnly
                    };
                    typing.update(cx, |log, cx| log.set_typing_look(look, cx));
                }),
                theme,
            ))
            .child(heading("Background", theme))
            .child(setting(
                "Dotted background",
                "A faint grid of dots behind the messages",
                Switch::new("backdrop-dots", dots).on_toggle(move |on, _, cx| {
                    let look = if on { Backdrop::Dots } else { Backdrop::Plain };
                    backdrop.update(cx, |log, cx| log.set_backdrop(look, cx));
                }),
                theme,
            ))
    }
}

fn heading(title: &'static str, theme: Theme) -> Div {
    div()
        .px_5()
        .pt_3()
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme.muted))
        .child(title)
}

/// One setting's row: what it is, a line on what it does, and `control`.
fn setting(
    title: &'static str,
    detail: &'static str,
    control: impl IntoElement,
    theme: Theme,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_5()
        .py_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(title)
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(rgb(theme.muted))
                        .child(detail),
                ),
        )
        .child(control)
}
