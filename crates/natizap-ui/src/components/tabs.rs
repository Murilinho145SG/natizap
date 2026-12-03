//! Tabs: a row of pills naming what a place holds, one of them shown,
//! each closing from its own button.

use gpui::prelude::*;
use gpui::{App, ClickEvent, Div, FontWeight, SharedString, Stateful, Window, div, px, rgb, svg};

use crate::Icon;
use crate::components::badge::{BadgeTone, badge};
use crate::theme::Theme;

/// How tall a tab is.
pub const TAB_HEIGHT: f32 = 30.0;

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
}

/// The tab `id` names, saying `face`; its close button calls `on_close`.
/// Choosing it, and dragging it, are its caller's to handle.
#[must_use]
pub fn tab(
    id: impl Into<SharedString>,
    face: TabFace,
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
        .rounded_full()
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
        .pl_3()
        .pr_1()
        .rounded_full()
        .cursor_pointer()
        .text_sm()
        .map(|tab| {
            if face.active {
                theme
                    .glass_low(tab.bg(rgb(theme.raised)))
                    .text_color(rgb(theme.text))
                    .font_weight(FontWeight::MEDIUM)
            } else {
                tab.text_color(rgb(theme.muted))
                    .hover(|style| style.bg(rgb(theme.panel)).text_color(rgb(theme.text)))
            }
        })
        .child(div().min_w_0().truncate().child(face.title))
        .children(
            face.badge
                .map(|count| badge(count, BadgeTone::Accent, theme)),
        )
        .child(close)
}

/// A row of tabs, for the gallery to show.
pub(crate) fn tabs_demo(theme: Theme) -> Div {
    let face = |title: &'static str, badge: Option<&'static str>, active| TabFace {
        title: title.into(),
        badge: badge.map(Into::into),
        active,
    };
    div().w(px(420.0)).child(
        tab_row("gallery-tabs")
            .child(tab(
                "gallery-tab-a",
                face("Design team", None, true),
                |_, _| {},
                theme,
            ))
            .child(tab(
                "gallery-tab-b",
                face("Mom", Some("3"), false),
                |_, _| {},
                theme,
            ))
            .child(tab(
                "gallery-tab-c",
                face("Accounting", None, false),
                |_, _| {},
                theme,
            )),
    )
}
