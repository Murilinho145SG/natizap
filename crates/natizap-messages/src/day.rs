//! Days and months as the interface names them, in its language: the
//! headings that separate a conversation's days, as the phone names
//! them, and the dates the chat's media are listed by.

use chrono::{Datelike as _, Local, NaiveDate, TimeZone as _};
use gpui::prelude::*;
use gpui::{App, Div, SharedString, div, px, rgb};
use natizap_ui::Tr as _;
use natizap_ui::i18n::{fill, month_name, weekday_name};
use natizap_ui::theme::ActiveTheme as _;

/// A day's name, as it heads the day's messages.
pub(crate) fn day_pill(day: NaiveDate, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .px_3()
        .py_1()
        .rounded(theme.capsule())
        .bg(rgb(theme.panel))
        .text_size(px(12.0))
        .text_color(rgb(theme.muted))
        .child(day_heading(day, Local::now().date_naive(), cx))
}

/// "Today", "Yesterday", a weekday within the week, or else a date, with
/// its year when not this one.
fn day_heading(day: NaiveDate, today: NaiveDate, cx: &App) -> SharedString {
    match (today - day).num_days() {
        ..=0 => cx.tr("Today").into(),
        1 => cx.tr("Yesterday").into(),
        2..=6 => capitalized(cx.tr(weekday_name(day.weekday()))).into(),
        _ => {
            let template = if day.year() == today.year() {
                cx.tr("{day} {month}")
            } else {
                cx.tr("{day} {month} {year}")
            };
            fill(
                template,
                &[
                    ("day", &day.day().to_string()),
                    ("month", cx.tr(month_name(day.month()))),
                    ("year", &day.year().to_string()),
                ],
            )
            .into()
        }
    }
}

/// `text` with its first letter upper case, as a heading starts:
/// Portuguese writes weekdays in lower case.
fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The day `sent_at` falls on: "12 November".
pub(crate) fn short_day(sent_at: i64, cx: &App) -> String {
    Local
        .timestamp_opt(sent_at, 0)
        .single()
        .map_or_default(|time| {
            fill(
                cx.tr("{day} {month}"),
                &[
                    ("day", &time.day().to_string()),
                    ("month", cx.tr(month_name(time.month()))),
                ],
            )
        })
}

/// A month's heading: "November 2026", or "Earlier" for messages with no
/// readable time.
pub(crate) fn month_heading(month: Option<(i32, u32)>, cx: &App) -> String {
    month.map_or_else(
        || cx.tr("Earlier").to_owned(),
        |(year, month)| {
            capitalized(&fill(
                cx.tr("{month} {year}"),
                &[
                    ("month", cx.tr(month_name(month))),
                    ("year", &year.to_string()),
                ],
            ))
        },
    )
}
