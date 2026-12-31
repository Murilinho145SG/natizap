//! Tabs: a row of pills naming what a place holds, one of them shown,
//! each closing from its own button. A passing tab, one the next thing
//! looked at takes over, reads quieter than a kept one.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Div, FontWeight, SharedString, Stateful, Window, div, px, rgb, svg,
};

use crate::Icon;
use crate::avatar::avatar;
use crate::components::badge::{BadgeTone, badge};
use crate::theme::Theme;

/// How tall a tab is.
pub const TAB_HEIGHT: f32 = 30.0;

/// How big a picture leading a tab is drawn.
pub const TAB_PICTURE: f32 = 18.0;

/// A row for tabs, scrolling sideways when they do not fit.
#[must_use]
pub fn tab_row(id: impl Into<SharedString>) -> Stateful<Div> {
    let id: SharedString = id.into();
    div()
        .id(id)
        .h(px(TAB_HEIGHT))
        .flex()
        .items_center()
        .gap_1()
        .overflow_x_scroll()
}

/// What a tab says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabFace {
    /// Its name.
    pub title: SharedString,
    /// A count beside the name, such as unread messages.
    pub badge: Option<SharedString>,
    /// Whether it is the tab shown.
    pub active: bool,
    /// Whether it is passing: the next thing looked at takes it over.
    pub passing: bool,
}

/// The tab `id` names, saying `face` after `leading`, such as a picture;
/// its close button calls `on_close`. Choosing it, and dragging it, are
/// its caller's to handle.
#[must_use]
pub fn tab(
    id: impl Into<SharedString>,
    face: TabFace,
    leading: Option<AnyElement>,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    theme: Theme,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let group = SharedString::from(format!("tab-{id}"));
    let close = div()
        .id(SharedString::from(format!("{id}-close")))
        .size(px(18.0))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(theme.capsule())
        .hover(|style| style.bg(rgb(theme.line)))
        .on_click(move |_: &ClickEvent, window, cx| {
            cx.stop_propagation();
            on_close(window, cx);
        })
        .child(
            svg()
                .path(Icon::Close.path())
                .size(px(11.0))
                .text_color(rgb(theme.muted)),
        );
    let close = if face.active {
        close
    } else {
        close
            .invisible()
            .group_hover(group.clone(), Styled::visible)
    };
    div()
        .id(id)
        .group(group)
        .h(px(TAB_HEIGHT - 4.0))
        .max_w(px(200.0))
        .flex()
        .flex_none()
        .items_center()
        .gap_1p5()
        .pl(px(if leading.is_some() { 5.0 } else { 12.0 }))
        .pr_1()
        .rounded(theme.capsule())
        .cursor_pointer()
        .text_sm()
        .map(|tab| {
            // Passing reads quieter: the font has no italic to say so.
            if !face.active {
                tab.text_color(rgb(theme.muted))
                    .hover(|style| style.bg(rgb(theme.panel)).text_color(rgb(theme.text)))
            } else if face.passing {
                theme
                    .glass_low(tab.bg(rgb(theme.raised)))
                    .text_color(rgb(theme.text))
                    .opacity(0.75)
            } else {
                theme
                    .glass_low(tab.bg(rgb(theme.raised)))
                    .text_color(rgb(theme.text))
                    .font_weight(FontWeight::MEDIUM)
            }
        })
        .children(leading)
        .child(div().min_w_0().truncate().child(face.title))
        .children(
            face.badge
                .map(|count| badge(count, BadgeTone::Accent, theme)),
        )
        .child(close)
}

/// A row of tabs, for the gallery to show.
pub(crate) fn tabs_demo(theme: Theme) -> Div {
    let shown = [
        ("Design team", None, true, false),
        ("Mom", Some("3"), false, false),
        ("Accounting", None, false, true),
    ];
    let row = shown.into_iter().enumerate().fold(
        tab_row("gallery-tabs"),
        |row, (index, (title, badge, active, passing))| {
            let face = TabFace {
                title: title.into(),
                badge: badge.map(Into::into),
                active,
                passing,
            };
            let picture = avatar(title, title, None, px(TAB_PICTURE)).into_any_element();
            row.child(tab(
                format!("gallery-tab-{index}"),
                face,
                Some(picture),
                |_, _| {},
                theme,
            ))
        },
    );
    div().w(px(460.0)).child(row)
}
