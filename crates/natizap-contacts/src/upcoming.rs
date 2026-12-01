//! What is coming up with the person or group whose profile shows: the
//! events on the calendar with them, handed in by the app.

use gpui::prelude::*;
use gpui::{Context, Div, SharedString, div, px, rgb, svg};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Icon, Tr as _};

use crate::panel::ProfilePanel;

/// An event on the calendar with the person or group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upcoming {
    /// What it is.
    pub title: SharedString,
    /// When, as it reads: "Tomorrow · 15:00".
    pub when: SharedString,
}

impl ProfilePanel {
    /// Shows `upcoming`, soonest first, the events with them.
    pub fn set_upcoming(&mut self, upcoming: Vec<Upcoming>, cx: &mut Context<Self>) {
        if self.upcoming != upcoming {
            self.upcoming = upcoming;
            cx.notify();
        }
    }

    /// The "Coming up" section, while anything is.
    pub(crate) fn upcoming_section(&self, cx: &Context<Self>) -> Option<Div> {
        if self.upcoming.is_empty() {
            return None;
        }
        let theme = *cx.theme();
        Some(
            div()
                .w_full()
                .px_2()
                .pb_3()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(12.0))
                        .text_color(rgb(theme.accent))
                        .child(
                            svg()
                                .path(Icon::Calendar.path())
                                .size(px(14.0))
                                .text_color(rgb(theme.accent)),
                        )
                        .child(cx.tr("COMING UP")),
                )
                .children(self.upcoming.iter().map(|event| {
                    div()
                        .flex()
                        .items_baseline()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(14.0))
                                .child(event.title.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(12.5))
                                .text_color(rgb(theme.muted))
                                .child(event.when.clone()),
                        )
                })),
        )
    }
}
