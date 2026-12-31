//! A shortcut's keys drawn as keycaps, one per key.

use gpui::prelude::*;
use gpui::{Div, FontWeight, div, px, rgb};

use crate::Shortcut;
use crate::theme::Theme;

/// `shortcut`'s keys, each on a keycap: `Ctrl` `K`.
#[must_use]
pub fn keycaps(shortcut: Shortcut, theme: Theme) -> Div {
    div()
        .flex()
        .gap_1()
        .children(shortcut.parts().into_iter().map(|part| {
            div()
                .min_w(px(24.0))
                .h(px(24.0))
                .px_1p5()
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme.corner(6.0))
                .bg(rgb(theme.raised))
                .border_1()
                .border_color(rgb(theme.line))
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme.text))
                .child(part)
        }))
}
