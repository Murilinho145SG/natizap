//! What the places of the side column are built from: a title with its
//! actions, headings with an icon, and what shows while one is empty.

use gpui::prelude::*;
use gpui::{Div, FontWeight, SharedString, Stateful, div, px, rgb, svg};

use crate::Icon;
use crate::components::keycaps::keycaps;
use crate::shortcut::Shortcut;
use crate::theme::{DISPLAY_FONT, Theme};

/// The title heading a place in the side column. The place's actions,
/// round ghost buttons, go after it as children.
#[must_use]
pub fn place_title(title: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .min_h(px(36.0))
        .pl_5()
        .pr_3()
        .mt_3()
        .mb_2()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(DISPLAY_FONT)
                .text_size(px(24.0))
                .font_weight(FontWeight::BOLD)
                .child(title.into()),
        )
}

/// A quiet heading over the rows of one day in a list. The caller gives
/// it its room.
#[must_use]
pub fn day_title(text: impl Into<SharedString>, theme: Theme) -> Div {
    div()
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme.muted))
        .child(text.into())
}

/// A quiet heading over a part of a list or of a settings page: `icon`,
/// then `text`. The caller gives it its room.
#[must_use]
pub fn section_title(icon: Icon, text: impl Into<SharedString>, theme: Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme.muted))
        .child(
            svg()
                .path(icon.path())
                .size(px(15.0))
                .flex_none()
                .text_color(rgb(theme.muted)),
        )
        .child(div().min_w_0().truncate().child(text.into()))
}

/// `icon` on a round surface `size` pixels wide, where a picture would sit.
#[must_use]
pub fn icon_disc(icon: Icon, size: f32, theme: Theme) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgb(theme.raised))
        .child(
            svg()
                .path(icon.path())
                .size(px(size * 0.46))
                .text_color(rgb(theme.text)),
        )
}

/// What a list says while it holds nothing: `icon`, `title`, and
/// `detail` on what will fill it.
#[must_use]
pub fn list_empty(
    icon: Icon,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    theme: Theme,
) -> Div {
    div()
        .px_8()
        .pt_16()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .text_center()
        .child(icon_disc(icon, 56.0, theme).mb_3())
        .child(div().font_weight(FontWeight::MEDIUM).child(title.into()))
        .child(
            div()
                .text_size(px(13.5))
                .text_color(rgb(theme.muted))
                .child(detail.into()),
        )
}

/// Something to do from an empty pane: `icon`, its `title`, a line of
/// `detail`, and the `shortcut` that does it too. Add `on_click` to it.
#[must_use]
pub fn action_card(
    id: &'static str,
    icon: Icon,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    shortcut: Option<Shortcut>,
    theme: Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_3()
        .p_3()
        .rounded(theme.corner(12.0))
        .bg(rgb(theme.panel))
        .map(|card| theme.glass_low(card))
        .cursor_pointer()
        .hover(|card| card.bg(rgb(theme.raised)))
        .active(|card| card.opacity(0.7))
        .child(icon_disc(icon, 38.0, theme))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title.into()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.5))
                        .text_color(rgb(theme.muted))
                        .child(detail.into()),
                ),
        )
        .children(shortcut.map(|shortcut| keycaps(shortcut, theme)))
}
