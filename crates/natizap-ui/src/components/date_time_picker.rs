//! Picks a moment ahead: a month of days beside the hour and minute.
//! Moments before the earliest allowed cannot be picked: their days are
//! shown dimmed, and the time steps no further back than it.

use chrono::{Datelike as _, Duration, Months, NaiveDate, NaiveDateTime, NaiveTime, Timelike as _};
use gpui::prelude::*;
use gpui::{App, Context, Div, FontWeight, SharedString, Window, div, px, rgb};

use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::i18n::{Tr as _, month_name, weekday_name};
use crate::theme::{ActiveTheme as _, Theme};
use crate::{Icon, fill};

/// The minutes one step of the minute moves.
const MINUTE_STEP: i64 = 5;
const DAY_SIZE: f32 = 34.0;

/// A day and a time of day, picked no earlier than a given moment.
#[derive(Debug)]
pub struct DateTimePicker {
    /// The first day of the month shown.
    month: NaiveDate,
    chosen: NaiveDateTime,
    earliest: NaiveDateTime,
}

impl DateTimePicker {
    /// A picker allowing nothing before `earliest`, starting on the first
    /// full hour after it.
    #[must_use]
    pub fn new(earliest: NaiveDateTime) -> Self {
        let chosen = next_hour(earliest);
        Self {
            month: first_of_month(chosen.date()),
            chosen,
            earliest,
        }
    }

    /// The moment picked.
    #[must_use]
    pub fn chosen(&self) -> NaiveDateTime {
        self.chosen
    }

    /// Picks `day`, keeping the time of day where it allows.
    fn pick_day(&mut self, day: NaiveDate) {
        self.set(day.and_time(self.chosen.time()));
        self.month = first_of_month(self.chosen.date());
    }

    /// Moves the chosen moment by `step`, staying on its day.
    fn step(&mut self, step: Duration) {
        let day = self.chosen.date();
        let moved = self.chosen + step;
        let time = moved.time();
        self.set(day.and_time(time));
    }

    /// Picks `moment`, or the earliest allowed when it is before that.
    fn set(&mut self, moment: NaiveDateTime) {
        self.chosen = if moment < self.earliest {
            round_up(self.earliest)
        } else {
            moment
        };
    }

    fn shift_month(&mut self, forward: bool) {
        let months = Months::new(1);
        let shifted = if forward {
            self.month.checked_add_months(months)
        } else {
            self.month.checked_sub_months(months)
        };
        if let Some(month) = shifted.filter(|month| *month >= first_of_month(self.earliest.date()))
        {
            self.month = month;
        }
    }

    fn header(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let label = fill(
            "{month} {year}",
            &[
                ("month", cx.tr(month_name(self.month.month()))),
                ("year", &self.month.year().to_string()),
            ],
        );
        let can_go_back = self.month > first_of_month(self.earliest.date());
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                Button::new("picker-month-back")
                    .icon(Icon::ChevronLeft)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Small)
                    .round()
                    .when(can_go_back, |button| {
                        button.on_click(cx.listener(|this, _, _, cx| {
                            this.shift_month(false);
                            cx.notify();
                        }))
                    }),
            )
            .child(
                div()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.text))
                    .child(capitalized(&label)),
            )
            .child(
                Button::new("picker-month-on")
                    .icon(Icon::ChevronRight)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Small)
                    .round()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.shift_month(true);
                        cx.notify();
                    })),
            )
    }

    fn days(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let initials = WEEK.iter().map(|weekday| {
            let initial: String = cx
                .tr(weekday_name(*weekday))
                .chars()
                .next()
                .into_iter()
                .flat_map(char::to_uppercase)
                .collect();
            day_cell()
                .text_size(px(11.0))
                .text_color(rgb(theme.muted))
                .child(initial)
        });
        let earliest = self.earliest.date();
        let today = earliest;
        let chosen = self.chosen.date();
        let cells = month_days(self.month).into_iter().map(|day| {
            let Some(day) = day else {
                return day_cell().into_any_element();
            };
            let open = day >= earliest;
            let picked = day == chosen;
            day_cell()
                .id(("picker-day", day.ordinal()))
                .rounded(theme.capsule())
                .text_size(px(13.0))
                .text_color(rgb(if picked {
                    theme.accent_ink
                } else if open {
                    theme.text
                } else {
                    theme.muted
                }))
                .when(!open, |cell| cell.opacity(0.45))
                .when(day == today && !picked, |cell| {
                    cell.font_weight(FontWeight::BOLD)
                        .text_color(rgb(theme.accent))
                })
                .when(picked, |cell| cell.bg(rgb(theme.accent)))
                .when(open && !picked, |cell| {
                    cell.cursor_pointer()
                        .hover(|cell| cell.bg(rgb(theme.raised)))
                })
                .when(open, |cell| {
                    cell.on_click(cx.listener(move |this, _, _, cx| {
                        this.pick_day(day);
                        cx.notify();
                    }))
                })
                .child(day.day().to_string())
                .into_any_element()
        });
        div()
            .flex()
            .flex_wrap()
            .w(px(DAY_SIZE * 7.0))
            .children(initials)
            .children(cells)
    }

    fn time(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let time = self.chosen.time();
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap_2()
            .child(Self::stepper(
                "hour",
                format!("{:02}", time.hour()),
                Duration::hours(1),
                theme,
                cx,
            ))
            .child(
                div()
                    .text_size(px(22.0))
                    .text_color(rgb(theme.muted))
                    .child(":"),
            )
            .child(Self::stepper(
                "minute",
                format!("{:02}", time.minute()),
                Duration::minutes(MINUTE_STEP),
                theme,
                cx,
            ))
    }

    /// A value between an arrow that moves it by `step` and one that
    /// moves it back.
    fn stepper(
        name: &'static str,
        value: String,
        step: Duration,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let arrow = |icon: Icon, id: &'static str, step: Duration, cx: &mut Context<Self>| {
            Button::new(SharedString::from(format!("picker-{name}-{id}")))
                .icon(icon)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Small)
                .round()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.step(step);
                    cx.notify();
                }))
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(arrow(Icon::ChevronUp, "up", step, cx))
            .child(
                div()
                    .text_size(px(26.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.text))
                    .child(value),
            )
            .child(arrow(Icon::ChevronDown, "down", -step, cx))
    }
}

impl Render for DateTimePicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        div()
            .flex()
            .gap_5()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.header(theme, cx))
                    .child(self.days(theme, cx)),
            )
            .child(self.time(theme, cx))
    }
}

/// The week as the picker's columns run, from Sunday, as calendars in
/// Brazil and the United States start it.
const WEEK: [chrono::Weekday; 7] = [
    chrono::Weekday::Sun,
    chrono::Weekday::Mon,
    chrono::Weekday::Tue,
    chrono::Weekday::Wed,
    chrono::Weekday::Thu,
    chrono::Weekday::Fri,
    chrono::Weekday::Sat,
];

fn day_cell() -> Div {
    div()
        .size(px(DAY_SIZE))
        .flex()
        .items_center()
        .justify_center()
}

fn first_of_month(day: NaiveDate) -> NaiveDate {
    day.with_day(1).unwrap_or(day)
}

/// The days of the month starting at `first`, in the picker's columns:
/// blanks before the first so it falls under its weekday.
fn month_days(first: NaiveDate) -> Vec<Option<NaiveDate>> {
    let blanks = first.weekday().num_days_from_sunday() as usize;
    let days = first
        .iter_days()
        .take_while(|day| day.month() == first.month());
    std::iter::repeat_n(None, blanks)
        .chain(days.map(Some))
        .collect()
}

/// The first full hour after `moment`.
fn next_hour(moment: NaiveDateTime) -> NaiveDateTime {
    let hour = moment
        .date()
        .and_time(NaiveTime::from_hms_opt(moment.hour(), 0, 0).unwrap_or(NaiveTime::MIN));
    hour + Duration::hours(1)
}

/// `moment`, or the next whole step of minutes after it.
fn round_up(moment: NaiveDateTime) -> NaiveDateTime {
    let minutes = i64::from(moment.minute());
    let past = minutes % MINUTE_STEP;
    let whole = moment
        .with_second(0)
        .and_then(|moment| moment.with_nanosecond(0))
        .unwrap_or(moment);
    if past == 0 && whole == moment {
        moment
    } else {
        whole + Duration::minutes(MINUTE_STEP - past)
    }
}

/// `text` with its first letter capital: month names are lowercase in
/// Portuguese, but head the picker.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The picker as the components window shows it, from now on.
pub(crate) fn date_time_picker_demo(cx: &mut App) -> gpui::Entity<DateTimePicker> {
    let now = chrono::Local::now().naive_local();
    cx.new(|_| DateTimePicker::new(now))
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn at(text: &str) -> Result<NaiveDateTime, chrono::ParseError> {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M")
    }

    fn day(year: i32, month: u32, day: u32) -> Result<NaiveDate, &'static str> {
        NaiveDate::from_ymd_opt(year, month, day).ok_or("an invalid test day")
    }

    #[test]
    fn starts_on_the_next_full_hour() -> TestResult {
        let picker = DateTimePicker::new(at("2026-12-15 14:20")?);
        assert_eq!(picker.chosen(), at("2026-12-15 15:00")?);
        let picker = DateTimePicker::new(at("2026-12-31 23:40")?);
        assert_eq!(picker.chosen(), at("2027-01-01 00:00")?);
        Ok(())
    }

    #[test]
    fn never_steps_before_the_earliest_moment() -> TestResult {
        let mut picker = DateTimePicker::new(at("2026-12-15 14:22")?);
        picker.step(-Duration::hours(1));
        assert_eq!(picker.chosen(), at("2026-12-15 14:25")?);
        picker.pick_day(day(2026, 12, 14)?);
        assert_eq!(picker.chosen(), at("2026-12-15 14:25")?);
        Ok(())
    }

    #[test]
    fn steps_wrap_within_the_day() -> TestResult {
        let mut picker = DateTimePicker::new(at("2026-12-15 08:00")?);
        picker.pick_day(day(2026, 12, 20)?);
        picker.step(Duration::hours(15));
        assert_eq!(picker.chosen(), at("2026-12-20 00:00")?);
        picker.step(-Duration::minutes(MINUTE_STEP));
        assert_eq!(picker.chosen(), at("2026-12-20 23:55")?);
        Ok(())
    }

    #[test]
    fn a_month_starts_under_its_weekday() -> TestResult {
        // December 2026 begins on a Tuesday.
        let days = month_days(day(2026, 12, 1)?);
        assert_eq!(days.iter().take_while(|day| day.is_none()).count(), 2);
        assert_eq!(days.iter().flatten().count(), 31);
        Ok(())
    }

    #[test]
    fn does_not_go_back_past_the_earliest_month() -> TestResult {
        let mut picker = DateTimePicker::new(at("2026-12-15 08:00")?);
        picker.shift_month(false);
        assert_eq!(picker.month, day(2026, 12, 1)?);
        picker.shift_month(true);
        assert_eq!(picker.month, day(2027, 1, 1)?);
        Ok(())
    }
}
