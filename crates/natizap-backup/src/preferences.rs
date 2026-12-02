//! What the user chose about backups, kept in `backup.conf` as
//! `key=value` lines so it reads back across versions.

use std::fmt::Write as _;
use std::path::PathBuf;

use crate::key::Lock;

/// How often backups run by themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Schedule {
    /// Only when asked.
    Off,
    /// Once a day.
    #[default]
    Daily,
    /// Once a week.
    Weekly,
}

impl Schedule {
    /// Every choice, as the settings list them.
    pub(crate) const ALL: [Self; 3] = [Self::Off, Self::Daily, Self::Weekly];

    /// How long after one backup the next is due, in seconds.
    pub(crate) fn every(self) -> Option<i64> {
        match self {
            Self::Off => None,
            Self::Daily => Some(24 * 60 * 60),
            Self::Weekly => Some(7 * 24 * 60 * 60),
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Off => "Manually",
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
        }
    }
}

/// The backup settings.
#[derive(Debug, Clone, Default)]
pub(crate) struct Preferences {
    /// Where backups are written.
    pub(crate) folder: Option<PathBuf>,
    pub(crate) schedule: Schedule,
    /// Whether photos, videos and documents go in.
    pub(crate) media: bool,
    /// The public half of the backup key, once there is one.
    pub(crate) lock: Option<Lock>,
    /// When the last backup finished, in seconds since the epoch.
    pub(crate) last: Option<i64>,
}

impl Preferences {
    /// Reads the file's `text`; unknown and garbled lines keep defaults.
    pub(crate) fn parse(text: &str) -> Self {
        let mut preferences = Self {
            media: true,
            ..Self::default()
        };
        for (key, value) in text
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(key, value)| (key.trim(), value.trim()))
        {
            match key {
                "folder" if !value.is_empty() => preferences.folder = Some(PathBuf::from(value)),
                "schedule" => {
                    if let Some(schedule) = Schedule::ALL.into_iter().find(|s| s.key() == value) {
                        preferences.schedule = schedule;
                    }
                }
                "media" => preferences.media = value != "off",
                "lock" => preferences.lock = Lock::parse(value),
                "last" => preferences.last = value.parse().ok(),
                _ => {}
            }
        }
        preferences
    }

    /// The file's text.
    pub(crate) fn format(&self) -> String {
        let mut text = String::new();
        if let Some(folder) = &self.folder {
            let _ = writeln!(text, "folder={}", folder.display());
        }
        let _ = writeln!(text, "schedule={}", self.schedule.key());
        let _ = writeln!(text, "media={}", if self.media { "on" } else { "off" });
        if let Some(lock) = &self.lock {
            let _ = writeln!(text, "lock={}", lock.text());
        }
        if let Some(last) = self.last {
            let _ = writeln!(text, "last={last}");
        }
        text
    }

    /// Whether a backup is due at `now`, by the schedule.
    pub(crate) fn due(&self, now: i64) -> bool {
        self.folder.is_some()
            && self.lock.is_some()
            && self
                .schedule
                .every()
                .is_some_and(|every| self.last.is_none_or(|last| now - last >= every))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::BackupKey;

    #[test]
    fn reads_back_what_it_wrote() {
        let (_, lock) = BackupKey::generate();
        let preferences = Preferences {
            folder: Some(PathBuf::from("/media/disk/backups")),
            schedule: Schedule::Weekly,
            media: false,
            lock: Some(lock.clone()),
            last: Some(1_700_000_000),
        };
        let read = Preferences::parse(&preferences.format());
        assert_eq!(read.folder, preferences.folder);
        assert_eq!(read.schedule, Schedule::Weekly);
        assert!(!read.media);
        assert_eq!(read.lock.map(|lock| lock.text()), Some(lock.text()));
        assert_eq!(read.last, preferences.last);
    }

    #[test]
    fn is_due_once_the_schedule_comes_round() {
        let (_, lock) = BackupKey::generate();
        let mut preferences = Preferences::parse("");
        assert!(preferences.media);
        assert!(!preferences.due(0), "no folder nor key yet");
        preferences.folder = Some(PathBuf::from("/b"));
        preferences.lock = Some(lock);
        assert!(preferences.due(0), "never backed up");
        preferences.last = Some(1_000);
        assert!(!preferences.due(1_000 + 3_600));
        assert!(preferences.due(1_000 + 24 * 3_600));
        preferences.schedule = Schedule::Off;
        assert!(!preferences.due(i64::MAX));
    }
}
