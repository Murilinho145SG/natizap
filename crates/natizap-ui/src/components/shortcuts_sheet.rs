//! Every keyboard shortcut, under its feature's heading, for people to
//! learn them.

use gpui::prelude::*;
use gpui::{Div, FontWeight, div, px, rgb};

use crate::hotkeys::HotkeyGroup;
use crate::theme::{DISPLAY_FONT, Theme};

/// The sheet listing `groups`' shortcuts, each with its keys as keycaps.
/// Put it in a [`dialog`](crate::dialog) to show it over the window.
#[must_use]
pub fn shortcuts_sheet(groups: &[HotkeyGroup], theme: Theme) -> Div {
    let groups = groups.iter().map(|group| {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .pb_1()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.muted))
                    .child(group.title()),
            )
            .children(group.listed().map(|hotkey| {
                div()
                    .h(px(32.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(rgb(theme.text))
                            .child(hotkey.what()),
                    )
                    .child(keycaps(&hotkey.shortcut().parts(), theme))
            }))
    });
    div()
        .w(px(520.0))
        .p_6()
        .flex()
        .flex_col()
        .gap_5()
        .rounded_xl()
        .bg(rgb(theme.panel))
        .map(|surface| theme.glass(surface))
        .child(
            div()
                .font_family(DISPLAY_FONT)
                .font_weight(FontWeight::BOLD)
                .text_size(px(18.0))
                .text_color(rgb(theme.text))
                .child("Keyboard shortcuts"),
        )
        .children(groups)
}

fn keycaps(parts: &[String], theme: Theme) -> Div {
    div().flex().gap_1().children(parts.iter().map(|part| {
        div()
            .min_w(px(24.0))
            .h(px(24.0))
            .px_1p5()
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .bg(rgb(theme.raised))
            .border_1()
            .border_color(rgb(theme.line))
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(theme.text))
            .child(part.clone())
    }))
}
