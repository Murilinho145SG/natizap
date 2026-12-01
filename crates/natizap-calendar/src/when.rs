//! When a message says something happens: "amanhã às 15h", "sexta",
//! "dia 12", "12/03", "tomorrow at 3pm", read against the moment it was
//! sent, in Portuguese and English.

use chrono::{Datelike as _, Days, Months, NaiveDate, NaiveDateTime, NaiveTime, Weekday};

use crate::words::has_phrase;

/// The day something happens, and its time when the message gave one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct When {
    /// The day.
    pub date: NaiveDate,
    /// The time of day, when said.
    pub time: Option<NaiveTime>,
}

impl When {
    /// The moment it starts: its time, or the start of its day.
    #[must_use]
    pub fn start(&self) -> NaiveDateTime {
        self.date.and_time(self.time.unwrap_or(NaiveTime::MIN))
    }

    /// How it reads in one line, seen on `today`: "Tomorrow · 15:00".
    #[must_use]
    pub fn label(&self, today: NaiveDate) -> String {
        let day = day_label(self.date, today);
        match self.time {
            Some(time) => format!("{day} · {}", time.format("%H:%M")),
            None => day,
        }
    }

    /// This, with what `later` says in place of what it says itself: a
    /// reply such as "bora, mas às 16h" moves the time and keeps the day.
    #[must_use]
    pub(crate) fn amended(self, later: Said) -> Self {
        Self {
            date: later.date.unwrap_or(self.date),
            time: later.time.or(self.time),
        }
    }
}

/// What a message says of when, each part only when it says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Said {
    pub(crate) date: Option<NaiveDate>,
    pub(crate) time: Option<NaiveTime>,
}

impl Said {
    /// Whether the message named a day or a time at all.
    pub(crate) fn any(self) -> bool {
        self.date.is_some() || self.time.is_some()
    }

    /// The moment meant, from `now`: a time alone is today if still ahead,
    /// tomorrow otherwise.
    pub(crate) fn resolve(self, now: NaiveDateTime) -> Option<When> {
        let date = match (self.date, self.time) {
            (Some(date), _) => date,
            (None, Some(time)) if time > now.time() => now.date(),
            (None, Some(_)) => now.date().succ_opt()?,
            (None, None) => return None,
        };
        Some(When {
            date,
            time: self.time,
        })
    }
}

/// What `words` (see [`crate::words::words`]) say of when, read at `now`.
pub(crate) fn read(words: &[String], now: NaiveDateTime) -> Said {
    Said {
        date: date(words, now.date()),
        time: time(words),
    }
}

fn date(words: &[String], today: NaiveDate) -> Option<NaiveDate> {
    if has_phrase(words, &["depois", "de", "amanha"])
        || has_phrase(words, &["day", "after", "tomorrow"])
    {
        return today.checked_add_days(Days::new(2));
    }
    for (index, word) in words.iter().enumerate() {
        let next = words.get(index + 1).map(String::as_str);
        let found = match word.as_str() {
            "hoje" | "hj" | "today" | "tonight" => Some(today),
            "amanha" | "amnh" | "tomorrow" | "tmrw" | "tomorow" => today.succ_opt(),
            "dia" => next.and_then(|day| day_of_month(day, today)),
            _ => weekday(word)
                .map(|weekday| next_weekday(today, weekday))
                .or_else(|| numeric_date(word, today))
                .or_else(|| named_date(words, index, today)),
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

fn weekday(word: &str) -> Option<Weekday> {
    Some(match word {
        "segunda" | "monday" => Weekday::Mon,
        "terca" | "tuesday" => Weekday::Tue,
        "quarta" | "wednesday" => Weekday::Wed,
        "quinta" | "thursday" => Weekday::Thu,
        "sexta" | "friday" => Weekday::Fri,
        "sabado" | "saturday" => Weekday::Sat,
        "domingo" | "sunday" => Weekday::Sun,
        _ => return None,
    })
}

/// The next `weekday` after `today`: said on a Friday, "sexta" is a week
/// ahead, as "hoje" would name today.
fn next_weekday(today: NaiveDate, weekday: Weekday) -> NaiveDate {
    let ahead = (weekday.num_days_from_monday() + 7 - today.weekday().num_days_from_monday()) % 7;
    let ahead = if ahead == 0 { 7 } else { ahead };
    today + Days::new(u64::from(ahead))
}

/// "dia 12": the 12th of this month, or of the next once it has passed.
fn day_of_month(word: &str, today: NaiveDate) -> Option<NaiveDate> {
    let day: u32 = word.parse().ok()?;
    let this_month = today.with_day(day);
    match this_month {
        Some(date) if date >= today => Some(date),
        _ => today
            .with_day(1)?
            .checked_add_months(Months::new(1))?
            .with_day(day),
    }
}

/// "12/03" or "12/03/2027": day first, as Brazil writes it; a date
/// without its year that has passed is next year's.
fn numeric_date(word: &str, today: NaiveDate) -> Option<NaiveDate> {
    let mut parts = word.split('/');
    let day: u32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let year = parts.next().map(str::parse::<i32>);
    if parts.next().is_some() {
        return None;
    }
    match year {
        Some(Ok(year)) => {
            let year = if year < 100 { 2000 + year } else { year };
            NaiveDate::from_ymd_opt(year, month, day)
        }
        Some(Err(_)) => None,
        None => upcoming(today, month, day),
    }
}

/// "12 de março", "March 12", "12 march".
fn named_date(words: &[String], index: usize, today: NaiveDate) -> Option<NaiveDate> {
    let month = month(&words[index])?;
    let number = |at: Option<usize>| -> Option<u32> {
        let word = words.get(at?)?;
        word.trim_end_matches(|c: char| c.is_ascii_alphabetic())
            .parse()
            .ok()
    };
    let day = if index >= 2 && words[index - 1] == "de" {
        number(Some(index - 2))
    } else {
        number(index.checked_sub(1)).or_else(|| number(Some(index + 1)))
    }?;
    upcoming(today, month, day)
}

fn month(word: &str) -> Option<u32> {
    const NAMES: [[&str; 2]; 12] = [
        ["janeiro", "january"],
        ["fevereiro", "february"],
        ["marco", "march"],
        ["abril", "april"],
        ["maio", "may"],
        ["junho", "june"],
        ["julho", "july"],
        ["agosto", "august"],
        ["setembro", "september"],
        ["outubro", "october"],
        ["novembro", "november"],
        ["dezembro", "december"],
    ];
    NAMES
        .iter()
        .position(|names| names.contains(&word))
        .and_then(|index| u32::try_from(index + 1).ok())
}

/// The next `day` of `month` from `today` on.
fn upcoming(today: NaiveDate, month: u32, day: u32) -> Option<NaiveDate> {
    let this_year = NaiveDate::from_ymd_opt(today.year(), month, day)?;
    if this_year >= today {
        Some(this_year)
    } else {
        NaiveDate::from_ymd_opt(today.year() + 1, month, day)
    }
}

fn time(words: &[String]) -> Option<NaiveTime> {
    let has = |word: &str| words.iter().any(|said| said == word);
    if has("meiodia") || has_phrase(words, &["meio", "dia"]) || has("noon") {
        return NaiveTime::from_hms_opt(12, 0, 0);
    }
    if has("meianoite") || has_phrase(words, &["meia", "noite"]) || has("midnight") {
        return Some(NaiveTime::MIN);
    }
    let afternoon = has("tarde") || has("noite") || has("pm") || has("evening") || has("tonight");
    let morning = has("manha") || has("am") || has("morning");
    for (index, word) in words.iter().enumerate() {
        let after_at = index > 0 && matches!(words[index - 1].as_str(), "as" | "at");
        if let Some((hour, minute, meridiem)) = clock(word, after_at) {
            let hour = match meridiem.or(if afternoon {
                Some(Meridiem::Pm)
            } else if morning {
                Some(Meridiem::Am)
            } else {
                None
            }) {
                Some(Meridiem::Pm) if hour < 12 => hour + 12,
                Some(Meridiem::Am) if hour == 12 => 0,
                // "às 3" means the afternoon: nobody meets at 3 a.m.
                None if (1..=7).contains(&hour) => hour + 12,
                Some(_) | None => hour,
            };
            return NaiveTime::from_hms_opt(hour, minute, 0);
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Meridiem {
    Am,
    Pm,
}

/// A time written in one word: "15h", "15h30", "15:30", "3pm", "3:30pm",
/// or a bare hour right after "às" or "at".
fn clock(word: &str, after_at: bool) -> Option<(u32, u32, Option<Meridiem>)> {
    let (rest, meridiem) = if let Some(rest) = word.strip_suffix("pm") {
        (rest, Some(Meridiem::Pm))
    } else if let Some(rest) = word.strip_suffix("am") {
        (rest, Some(Meridiem::Am))
    } else {
        (word, None)
    };
    let (hour, minute, marked) = if let Some((hour, minute)) = rest.split_once(['h', ':']) {
        (hour, minute, true)
    } else {
        (rest, "", meridiem.is_some())
    };
    if !marked && !after_at {
        return None;
    }
    let hour: u32 = hour.parse().ok()?;
    let minute: u32 = if minute.is_empty() {
        0
    } else if minute.len() == 2 {
        minute.parse().ok()?
    } else {
        return None;
    };
    let limit = if meridiem.is_some() { 12 } else { 23 };
    (hour <= limit && minute < 60 && (meridiem.is_none() || hour >= 1))
        .then_some((hour, minute, meridiem))
}

/// An event typed in one line, "Dentista sexta 14h": when it says, and
/// the rest of its words as the title. `None` when it names no day or
/// time.
#[must_use]
pub(crate) fn quick(text: &str, now: NaiveDateTime) -> Option<(String, When)> {
    let when = read(&crate::words::words(text), now).resolve(now)?;
    // Only the runs at either end: "Pay the rent on 10/12" keeps "the".
    let pieces: Vec<&str> = text.split_whitespace().collect();
    let only_when = |piece: &&&str| {
        let words = crate::words::words(piece);
        !words.is_empty() && words.iter().all(|word| says_when(word))
    };
    let start = pieces.iter().take_while(only_when).count();
    let end = pieces.len() - pieces[start..].iter().rev().take_while(only_when).count();
    let title = pieces[start..end]
        .join(" ")
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | '-' | '.' | '?' | '!'))
        .to_owned();
    let title = if title.is_empty() {
        text.trim().to_owned()
    } else {
        title
    };
    Some((title, when))
}

/// Whether `word` only says when: a day, a time, or the small words
/// around them.
fn says_when(word: &str) -> bool {
    const AROUND: &[&str] = &[
        "hoje",
        "hj",
        "amanha",
        "depois",
        "today",
        "tomorrow",
        "tonight",
        "day",
        "after",
        "dia",
        "de",
        "da",
        "do",
        "as",
        "at",
        "on",
        "the",
        "next",
        "proxima",
        "proximo",
        "que",
        "vem",
        "feira",
        "manha",
        "tarde",
        "noite",
        "morning",
        "afternoon",
        "evening",
        "meio",
        "meia",
        "noon",
        "midnight",
        "pm",
        "am",
        "em",
        "no",
        "na",
        "for",
        "by",
    ];
    AROUND.contains(&word)
        || weekday(word).is_some()
        || month(word).is_some()
        || clock(word, false).is_some()
        || word.contains('/')
        || word
            .trim_end_matches(|c: char| c.is_ascii_alphabetic())
            .parse::<u32>()
            .is_ok_and(|number| number <= 31)
}

/// How a day shows: "Today", "Tomorrow", or its weekday and date.
#[must_use]
pub(crate) fn day_label(date: NaiveDate, today: NaiveDate) -> String {
    if date == today {
        "Today".to_owned()
    } else if Some(date) == today.succ_opt() {
        "Tomorrow".to_owned()
    } else if date.year() == today.year() {
        date.format("%A, %-d %B").to_string()
    } else {
        date.format("%A, %-d %B %Y").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::words;

    /// Tuesday, 1 December 2026, 10:00.
    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 1)
            .and_then(|date| date.and_hms_opt(10, 0, 0))
            .unwrap_or_default()
    }

    fn when(text: &str) -> Option<(String, Option<String>)> {
        read(&words(text), now()).resolve(now()).map(|when| {
            (
                when.date.to_string(),
                when.time.map(|time| time.format("%H:%M").to_string()),
            )
        })
    }

    fn at(date: &str, time: Option<&str>) -> (String, Option<String>) {
        (date.to_owned(), time.map(str::to_owned))
    }

    #[test]
    fn reads_portuguese_days_and_times() {
        assert_eq!(
            when("Amanhã às 15h?"),
            Some(at("2026-12-02", Some("15:00")))
        );
        assert_eq!(
            when("depois de amanhã 9h30"),
            Some(at("2026-12-03", Some("09:30")))
        );
        assert_eq!(
            when("sexta às 3 da tarde"),
            Some(at("2026-12-04", Some("15:00")))
        );
        assert_eq!(when("bora terça?"), Some(at("2026-12-08", None)));
        assert_eq!(
            when("dia 25 meio dia"),
            Some(at("2026-12-25", Some("12:00")))
        );
        assert_eq!(
            when("dia 1 de manhã às 8"),
            Some(at("2026-12-01", Some("08:00")))
        );
        assert_eq!(
            when("15/01 às 20:00"),
            Some(at("2027-01-15", Some("20:00")))
        );
        assert_eq!(when("12 de março"), Some(at("2027-03-12", None)));
        assert_eq!(when("às 4 hoje"), Some(at("2026-12-01", Some("16:00"))));
    }

    #[test]
    fn reads_english_days_and_times() {
        assert_eq!(
            when("tomorrow at 3pm"),
            Some(at("2026-12-02", Some("15:00")))
        );
        assert_eq!(
            when("Friday 10:30am"),
            Some(at("2026-12-04", Some("10:30")))
        );
        assert_eq!(when("december 24th"), Some(at("2026-12-24", None)));
    }

    #[test]
    fn a_time_alone_is_the_next_one() {
        assert_eq!(when("às 11h"), Some(at("2026-12-01", Some("11:00"))));
        assert_eq!(when("9h"), Some(at("2026-12-02", Some("09:00"))));
    }

    #[test]
    fn a_quick_event_keeps_its_words_as_the_title() {
        let quick = |text| quick(text, now()).map(|(title, when)| (title, when.date.to_string()));
        assert_eq!(
            quick("Dentista sexta às 14h"),
            Some(("Dentista".to_owned(), "2026-12-04".to_owned()))
        );
        assert_eq!(
            quick("Pay the rent on 10/12"),
            Some(("Pay the rent".to_owned(), "2026-12-10".to_owned()))
        );
        assert_eq!(
            quick("amanhã"),
            Some(("amanhã".to_owned(), "2026-12-02".to_owned()))
        );
        assert_eq!(quick("Comprar pão"), None);
    }

    #[test]
    fn plain_numbers_and_words_say_nothing() {
        assert_eq!(when("tenho 3 gatos e 15 reais"), None);
        assert_eq!(when("a sexta-feira foi boa"), Some(at("2026-12-04", None)));
        assert_eq!(when("que horas são?"), None);
        assert_eq!(when("99h"), None);
    }
}
