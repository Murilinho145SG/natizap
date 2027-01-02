//! A row of colors to choose one of.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Div, Window, div, px, rgb};

use crate::theme::Theme;

/// The `colors`, each a dot, the one `chosen` ringed. A click on one tells
/// `on_choose` its place among them. `id` names the row in its window.
pub fn swatches(
    id: &'static str,
    colors: &[u32],
    chosen: usize,
    theme: Theme,
    on_choose: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Div {
    let on_choose = Rc::new(on_choose);
    div()
        .flex()
        .items_center()
        .gap_2()
        .children(colors.iter().enumerate().map(|(index, &color)| {
            let on_choose = Rc::clone(&on_choose);
            div()
                .id((id, index))
                .size(px(22.0))
                .rounded_full()
                .bg(rgb(color))
                .border_2()
                .border_color(rgb(if index == chosen {
                    theme.accent
                } else {
                    theme.line
                }))
                .cursor_pointer()
                .on_click(move |_, window, cx| on_choose(index, window, cx))
        }))
}
