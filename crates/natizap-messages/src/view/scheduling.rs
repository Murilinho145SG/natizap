//! Writing a message now to send it later: the send button's right-click
//! menu offers a few times, and a bar above the composer lists what waits
//! to go to the open chat, each with a way to give it up.

use chrono::{DateTime, Duration, Local, NaiveTime, TimeZone as _};
use gpui::prelude::*;
use gpui::{Context, Div, MouseButton, SharedString, Window, div, px, rgb, svg};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Icon, Menu, Tr as _, fill};

use super::ConversationView;
use super::picking_time::Purpose;
use crate::items::one_line;

impl ConversationView {
    /// Sends what the composer holds at `at`, in Unix seconds, and
    /// empties it.
    pub(super) fn send_later(&mut self, at: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.later = None;
        let text = self.composer.read(cx).text().trim().to_owned();
        if text.is_empty() {
            return;
        }
        self.log
            .update(cx, |log, cx| log.schedule(self.pane, text, at, cx));
        self.composer
            .update(cx, |composer, cx| composer.clear(window, cx));
        cx.notify();
    }

    /// The send button's menu of times to send later, while open.
    pub(super) fn later_menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let position = self.later_menu_at()?;
        let view = cx.weak_entity();
        let mut menu = Menu::new().on_dismiss({
            let view = view.clone();
            move |_, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.later = None;
                    cx.notify();
                });
            }
        });
        for (label, at) in later_choices(Local::now()) {
            let view = view.clone();
            menu = menu.action(Icon::Clock, cx.tr(label), move |window, cx| {
                let _ = view.update(cx, |this, cx| this.send_later(at, window, cx));
            });
        }
        menu = menu.action(
            Icon::Calendar,
            cx.tr("Pick date and time…"),
            move |_, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.pick_time(Purpose::SendLater, cx);
                });
            },
        );
        Some(menu.above(position))
    }

    /// The messages waiting to go to the open chat, above the composer.
    pub(super) fn scheduled_bar(&self, cx: &mut Context<Self>) -> Option<Div> {
        let theme = *cx.theme();
        let rows: Vec<(String, String, i64)> = self
            .log
            .read(cx)
            .scheduled_here(self.pane)
            .into_iter()
            .map(|scheduled| {
                (
                    scheduled.id.clone(),
                    one_line(&scheduled.text),
                    scheduled.at,
                )
            })
            .collect();
        if rows.is_empty() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .children(rows.into_iter().map(|(id, text, at)| {
                    let cancel = id.clone();
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(13.0))
                        .child(
                            svg()
                                .path(Icon::Clock.path())
                                .size(px(14.0))
                                .flex_none()
                                .text_color(rgb(theme.accent)),
                        )
                        .child(div().flex_none().text_color(rgb(theme.accent)).child(when(
                            at,
                            Local::now(),
                            |text| cx.tr(text),
                        )))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(rgb(theme.muted))
                                .child(text),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("unschedule-{id}")))
                                .size(px(24.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(theme.capsule())
                                .cursor_pointer()
                                .hover(|style| style.bg(rgb(theme.raised)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.log.update(cx, |log, cx| log.unschedule(&cancel, cx));
                                    }),
                                )
                                .child(
                                    svg()
                                        .path(Icon::Close.path())
                                        .size(px(14.0))
                                        .text_color(rgb(theme.muted)),
                                ),
                        )
                })),
        )
    }
}

/// The times offered to send later, from `now`: in an hour, tonight at
/// eight while that is more than an hour away, and tomorrow at nine; each
/// named in English, to translate where drawn.
pub(super) fn later_choices(now: DateTime<Local>) -> Vec<(&'static str, i64)> {
    let at = |day: DateTime<Local>, hour: u32| {
        NaiveTime::from_hms_opt(hour, 0, 0)
            .and_then(|time| {
                Local
                    .from_local_datetime(&day.date_naive().and_time(time))
                    .earliest()
            })
            .map(|time| time.timestamp())
    };
    let mut choices = vec![("In 1 hour", (now + Duration::hours(1)).timestamp())];
    if let Some(tonight) = at(now, 20).filter(|tonight| *tonight - now.timestamp() > 3600) {
        choices.push(("Tonight at 20:00", tonight));
    }
    if let Some(tomorrow) = at(now + Duration::days(1), 9) {
        choices.push(("Tomorrow at 09:00", tomorrow));
    }
    choices
}

/// When a scheduled message goes or a reminder rings: the time today, else the day and time,
/// its English text read through `tr`.
pub(super) fn when(
    at: i64,
    now: DateTime<Local>,
    tr: impl Fn(&'static str) -> &'static str,
) -> String {
    let Some(time) = Local.timestamp_opt(at, 0).single() else {
        return String::new();
    };
    if time.date_naive() == now.date_naive() {
        time.format("%H:%M").to_string()
    } else if time.date_naive() == (now + Duration::days(1)).date_naive() {
        fill(
            tr("Tomorrow {time}"),
            &[("time", &time.format("%H:%M").to_string())],
        )
    } else {
        time.format("%d/%m %H:%M").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: u32, minute: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 11, 20, hour, minute, 0)
            .single()
            .unwrap_or_else(|| panic!("the test time exists"))
    }

    fn labels(now: DateTime<Local>) -> Vec<String> {
        later_choices(now)
            .into_iter()
            .map(|(label, _)| label.to_owned())
            .collect()
    }

    #[test]
    fn offers_tonight_only_while_it_is_more_than_an_hour_away() {
        assert_eq!(
            labels(at(15, 0)),
            ["In 1 hour", "Tonight at 20:00", "Tomorrow at 09:00"]
        );
        assert_eq!(labels(at(19, 30)), ["In 1 hour", "Tomorrow at 09:00"]);
    }

    #[test]
    fn tomorrow_is_nine_in_the_morning() {
        let choices = later_choices(at(22, 0));
        assert_eq!(
            choices.last().map(|(_, when)| *when),
            Some(at(9, 0).timestamp() + 24 * 3600)
        );
        assert_eq!(
            when(at(9, 0).timestamp() + 24 * 3600, at(22, 0), |text| text),
            "Tomorrow 09:00"
        );
    }
}
