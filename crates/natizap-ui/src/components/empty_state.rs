//! What a pane shows with nothing in it yet: an icon, what to do, and
//! what can be done from it.

use gpui::prelude::*;
use gpui::{AnyElement, Div, FontWeight, SharedString, Stateful, div, px, rgb};

use crate::Icon;
use crate::components::place::icon_disc;
use crate::theme::Theme;

/// A pane's empty state: `icon`, `title`, a line of `detail` and, `below`
/// them, what can be done from it, as [`action_card`](crate::action_card)s.
/// Centered, and scrolled in a pane too short for it.
#[must_use]
pub fn empty_state(
    icon: Icon,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    below: impl IntoIterator<Item = AnyElement>,
    theme: Theme,
) -> Stateful<Div> {
    let title = title.into();
    // Rises in each time the place changes, so switching places on the
    // rail shows where the user went.
    let id = SharedString::from(format!("empty-{title}"));
    let content = div()
        // Margins center it where there is room and, unlike centering its
        // parent, leave its top within reach of scrolling where there is not.
        .my_auto()
        .flex_none()
        .w_full()
        .px_6()
        .py_4()
        .flex()
        .flex_col()
        .items_center()
        .gap_3()
        .child(crate::motion::rise_in(
            id,
            div()
                .flex()
                .flex_col()
                .items_center()
                .text_center()
                .gap_1()
                .child(icon_disc(icon, 72.0, theme).mb_3())
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(13.5))
                        .text_color(rgb(theme.muted))
                        .child(detail.into()),
                ),
            10.0,
        ))
        .children(below);
    div()
        .id("empty-state")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .bg(rgb(theme.pane))
        .text_color(rgb(theme.text))
        .child(content)
}
