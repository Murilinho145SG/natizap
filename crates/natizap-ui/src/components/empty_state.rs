//! What a pane shows with nothing in it yet: a large faint icon, what to
//! do, and the shortcuts that do it.

use gpui::prelude::*;
use gpui::{Div, FontWeight, SharedString, div, px, rgb, svg};

use crate::components::keycaps::keycaps;
use crate::theme::Theme;
use crate::{Icon, Shortcut};

/// A pane's empty state: `icon`, `title`, then `hints`, each a shortcut
/// and what it does. More lines go after it as children.
#[must_use]
pub fn empty_state(
    icon: Icon,
    title: impl Into<SharedString>,
    hints: &[(Shortcut, &'static str)],
    theme: Theme,
) -> Div {
    let title = title.into();
    // Rises in each time the place changes, so switching places on the
    // rail shows where the user went.
    let id = SharedString::from(format!("empty-{title}"));
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .bg(rgb(theme.pane))
        .child(crate::motion::rise_in(
            id,
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .child(
                    svg()
                        .path(icon.path())
                        .size(px(56.0))
                        .text_color(rgb(theme.line)),
                )
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme.text))
                        .child(title),
                ),
            10.0,
        ))
        .when(!hints.is_empty(), |state| {
            state.child(
                div()
                    .pt_2()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(hints.iter().map(|(shortcut, what)| {
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_6()
                            .text_size(px(13.0))
                            .text_color(rgb(theme.muted))
                            .child(*what)
                            .child(keycaps(*shortcut, theme))
                    })),
            )
        })
}
