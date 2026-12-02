//! When Do Not Disturb holds: turned on by hand for a while, or on a
//! weekly schedule, and the chats that get through it anyway. Kept in a
//! small text file of `key=value` lines so it reads back across versions.

use chrono::{Datelike as _, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike as _};
use natizap_protocol::ChatId;

/// The time of day "until tomorrow morning" ends at.
const MORNING: Clock = Clock(8 * 60);
/// How times are written in the file: local wall time, to the minute.
const MOMENT: &str = "%Y-%m-%dT%H:%M";

/// A time of day, in minutes after midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Clock(u16);

impl Clock {
    const DAY: u16 = 24 * 60;

    /// The time of day `hours`:`minutes`, wrapping past midnight.
    #[must_use]
    pub fn new(hours: u16, minutes: u16) -> Self {
        Self((hours * 60 + minutes) % Self::DAY)
    }

    /// This time moved by `minutes`, either way, wrapping past midnight.
    #[must_use]
    pub fn moved(self, minutes: i32) -> Self {
        let day = i32::from(Self::DAY);
        let moved = (i32::from(self.0) + minutes).rem_euclid(day);
        Self(u16::try_from(moved).unwrap_or_default())
    }

    fn of(moment: NaiveDateTime) -> Self {
        let minutes = moment.hour() * 60 + moment.minute();
        Self(u16::try_from(minutes).unwrap_or_default())
    }

    fn on(self, day: NaiveDate) -> NaiveDateTime {
        let time = NaiveTime::from_hms_opt(u32::from(self.0 / 60), u32::from(self.0 % 60), 0)
            .unwrap_or_default();
        day.and_time(time)
    }

    fn parse(text: &str) -> Option<Self> {
        let (hours, minutes) = text.split_once(':')?;
        let (hours, minutes) = (hours.parse::<u16>().ok()?, minutes.parse::<u16>().ok()?);
        (hours < 24 && minutes < 60).then(|| Self::new(hours, minutes))
    }
}

impl std::fmt::Display for Clock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

/// Do Not Disturb on the days chosen, from one time to another; past
/// midnight when it ends earlier than it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    /// Whether the schedule is followed at all.
    pub on: bool,
    /// The days it starts on, Monday first.
    pub days: [bool; 7],
    /// When it starts.
    pub from: Clock,
    /// When it ends.
    pub to: Clock,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            on: false,
            days: [true; 7],
            from: Clock::new(22, 0),
            to: Clock::new(7, 0),
        }
    }
}

impl Schedule {
    /// When the stretch holding at `now` ends, if one does.
    fn ends(&self, now: NaiveDateTime) -> Option<NaiveDateTime> {
        if !self.on {
            return None;
        }
        let (today, time) = (now.date(), Clock::of(now));
        let starts = |day: NaiveDate| self.days[day.weekday().num_days_from_monday() as usize];
        let yesterday = today.pred_opt()?;
        let tomorrow = today.succ_opt()?;
        if self.from < self.to {
            (starts(today) && self.from <= time && time < self.to).then(|| self.to.on(today))
        } else if starts(today) && time >= self.from {
            Some(self.to.on(tomorrow))
        } else if starts(yesterday) && time < self.to {
            Some(self.to.on(today))
        } else {
            None
        }
    }
}

/// Do Not Disturb turned on or off by hand, overriding the schedule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Manual {
    on: bool,
    /// When the hand gives back to the schedule; never, when `None`.
    until: Option<NaiveDateTime>,
}

/// How long Do Not Disturb is turned on for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lasting {
    /// An hour from now.
    Hour,
    /// Until the next morning comes.
    Morning,
    /// Until it is turned off.
    Forever,
}

impl Lasting {
    /// Every choice, as the settings offer them.
    pub const ALL: [Self; 3] = [Self::Hour, Self::Morning, Self::Forever];

    /// Its name, in English, to be looked up when drawn.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Hour => "For 1 hour",
            Self::Morning => "Until tomorrow morning",
            Self::Forever => "Until I turn it off",
        }
    }

    fn until(self, now: NaiveDateTime) -> Option<NaiveDateTime> {
        match self {
            Self::Hour => Some(now + Duration::hours(1)),
            Self::Morning => {
                let today = MORNING.on(now.date());
                Some(if now < today {
                    today
                } else {
                    today + Duration::days(1)
                })
            }
            Self::Forever => None,
        }
    }
}

/// A chat that gets through Do Not Disturb, with what it was called when
/// let through, to list it without asking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allowed {
    /// The chat.
    pub chat: ChatId,
    /// What it was called.
    pub name: String,
}

/// When Do Not Disturb, holding now, ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ends {
    At(NaiveDateTime),
    /// Only when turned off.
    Never,
}

/// Everything the user chose about Do Not Disturb.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    manual: Option<Manual>,
    pub(crate) schedule: Schedule,
    pub(crate) allowed: Vec<Allowed>,
}

impl Plan {
    /// When Do Not Disturb, holding at `now`, ends; `None` when it does
    /// not hold.
    pub(crate) fn holds(&self, now: NaiveDateTime) -> Option<Ends> {
        match self
            .manual
            .filter(|manual| manual.until.is_none_or(|until| now < until))
        {
            Some(manual) if manual.on => Some(manual.until.map_or(Ends::Never, Ends::At)),
            Some(_) => None,
            None => self.schedule.ends(now).map(Ends::At),
        }
    }

    /// Forgets a turn by hand that has run out. Whether there was one.
    pub(crate) fn expire(&mut self, now: NaiveDateTime) -> bool {
        let expired = self
            .manual
            .is_some_and(|manual| manual.until.is_some_and(|until| now >= until));
        if expired {
            self.manual = None;
        }
        expired
    }

    pub(crate) fn turn_on(&mut self, lasting: Lasting, now: NaiveDateTime) {
        self.manual = Some(Manual {
            on: true,
            until: lasting.until(now),
        });
    }

    /// Turns it off; when the schedule holds, until its stretch ends.
    pub(crate) fn turn_off(&mut self, now: NaiveDateTime) {
        self.manual = self.schedule.ends(now).map(|ends| Manual {
            on: false,
            until: Some(ends),
        });
    }

    /// Reads the file's `text`. Unknown lines are skipped, and missing
    /// ones keep their default.
    pub(crate) fn parse(text: &str) -> Self {
        let mut plan = Self::default();
        let mut manual: Option<bool> = None;
        let mut until = None;
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let value = value.trim();
            match key.trim() {
                "manual" => manual = Some(value == "on"),
                "manual_until" => until = NaiveDateTime::parse_from_str(value, MOMENT).ok(),
                "schedule" => plan.schedule.on = value == "on",
                "days" if value.len() == 7 => {
                    for (day, flag) in plan.schedule.days.iter_mut().zip(value.chars()) {
                        *day = flag == '1';
                    }
                }
                "from" => plan.schedule.from = Clock::parse(value).unwrap_or(plan.schedule.from),
                "to" => plan.schedule.to = Clock::parse(value).unwrap_or(plan.schedule.to),
                "allow" => {
                    if let Some((chat, name)) = value.split_once('\t') {
                        plan.allowed.push(Allowed {
                            chat: ChatId::new(chat),
                            name: name.to_owned(),
                        });
                    }
                }
                _ => {}
            }
        }
        plan.manual = manual.map(|on| Manual { on, until });
        plan
    }

    /// The file's text.
    pub(crate) fn text(&self) -> String {
        let on = |on: bool| if on { "on" } else { "off" };
        let mut lines = Vec::new();
        if let Some(manual) = self.manual {
            lines.push(format!("manual={}", on(manual.on)));
            if let Some(until) = manual.until {
                lines.push(format!("manual_until={}", until.format(MOMENT)));
            }
        }
        let days: String = self
            .schedule
            .days
            .iter()
            .map(|on| if *on { '1' } else { '0' })
            .collect();
        lines.push(format!("schedule={}", on(self.schedule.on)));
        lines.push(format!("days={days}"));
        lines.push(format!("from={}", self.schedule.from));
        lines.push(format!("to={}", self.schedule.to));
        for allowed in &self.allowed {
            // A tab or a line break in a name would split the line.
            let name = allowed.name.replace(['\t', '\n', '\r'], " ");
            lines.push(format!("allow={}\t{name}", allowed.chat.as_str()));
        }
        lines.join("\n") + "\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: u32, hours: u32, minutes: u32) -> NaiveDateTime {
        // December 2026: the 7th is a Monday.
        NaiveDate::from_ymd_opt(2026, 12, day)
            .and_then(|date| date.and_hms_opt(hours, minutes, 0))
            .unwrap_or_default()
    }

    fn nights() -> Plan {
        Plan {
            schedule: Schedule {
                on: true,
                // Starting on weekdays only.
                days: [true, true, true, true, true, false, false],
                ..Schedule::default()
            },
            ..Plan::default()
        }
    }

    #[test]
    fn a_schedule_past_midnight_holds_into_the_next_morning() {
        let plan = nights();
        assert_eq!(plan.holds(at(7, 23, 0)), Some(Ends::At(at(8, 7, 0))));
        assert_eq!(plan.holds(at(8, 6, 59)), Some(Ends::At(at(8, 7, 0))));
        assert_eq!(plan.holds(at(8, 7, 0)), None);
        assert_eq!(plan.holds(at(8, 12, 0)), None);
    }

    #[test]
    fn a_schedule_starts_only_on_its_days() {
        let plan = nights();
        // Friday night starts, Saturday night does not.
        assert!(plan.holds(at(12, 6, 0)).is_some());
        assert_eq!(plan.holds(at(12, 23, 0)), None);
        assert_eq!(plan.holds(at(13, 6, 0)), None);
    }

    #[test]
    fn a_daytime_schedule_holds_between_its_times() {
        let plan = Plan {
            schedule: Schedule {
                on: true,
                from: Clock::new(9, 0),
                to: Clock::new(12, 30),
                ..Schedule::default()
            },
            ..Plan::default()
        };
        assert_eq!(plan.holds(at(9, 10, 0)), Some(Ends::At(at(9, 12, 30))));
        assert_eq!(plan.holds(at(9, 13, 0)), None);
    }

    #[test]
    fn turning_off_during_the_schedule_lasts_until_its_stretch_ends() {
        let mut plan = nights();
        plan.turn_off(at(7, 23, 0));
        assert_eq!(plan.holds(at(8, 1, 0)), None);
        assert!(plan.expire(at(8, 7, 0)));
        // The next night it holds again.
        assert!(plan.holds(at(8, 23, 0)).is_some());
    }

    #[test]
    fn turning_on_by_hand_lasts_as_long_as_chosen() {
        let mut plan = Plan::default();
        plan.turn_on(Lasting::Hour, at(7, 15, 0));
        assert_eq!(plan.holds(at(7, 15, 30)), Some(Ends::At(at(7, 16, 0))));
        assert_eq!(plan.holds(at(7, 16, 0)), None);
        plan.turn_on(Lasting::Morning, at(7, 15, 0));
        assert_eq!(plan.holds(at(8, 7, 59)), Some(Ends::At(at(8, 8, 0))));
        plan.turn_on(Lasting::Morning, at(8, 5, 0));
        assert_eq!(plan.holds(at(8, 5, 0)), Some(Ends::At(at(8, 8, 0))));
        plan.turn_on(Lasting::Forever, at(7, 15, 0));
        assert_eq!(plan.holds(at(30, 0, 0)), Some(Ends::Never));
        plan.turn_off(at(7, 16, 0));
        assert_eq!(plan.holds(at(7, 16, 0)), None);
    }

    #[test]
    fn reads_back_what_it_wrote() {
        let mut plan = nights();
        plan.turn_on(Lasting::Hour, at(7, 15, 0));
        plan.allowed.push(Allowed {
            chat: ChatId::new("5511900000001@s.whatsapp.net"),
            name: "Mom\twith a tab".into(),
        });
        let read = Plan::parse(&plan.text());
        assert_eq!(read.holds(at(7, 15, 30)), plan.holds(at(7, 15, 30)));
        assert_eq!(read.schedule, plan.schedule);
        assert_eq!(read.allowed[0].name, "Mom with a tab");
        assert_eq!(Plan::parse("days=10\nfrom=25:00\n"), Plan::default());
    }

    #[test]
    fn clocks_wrap_around_midnight() {
        assert_eq!(Clock::new(23, 30).moved(60), Clock::new(0, 30));
        assert_eq!(Clock::new(0, 0).moved(-30).to_string(), "23:30");
    }
}
