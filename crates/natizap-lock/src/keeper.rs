//! The lock itself: whether natizap has a password, whether it is locked
//! now, and when it locks again on its own.

use std::path::PathBuf;
use std::time::Duration;

use argon2::{Argon2, PasswordHasher as _, PasswordVerifier as _};
use gpui::{AppContext as _, Context, Task};

/// How long the window may be away (in the background, or closed to the
/// tray) before natizap locks again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LockAfter {
    /// As soon as the window goes to the background.
    Immediately,
    #[default]
    OneMinute,
    FifteenMinutes,
    OneHour,
}

impl LockAfter {
    /// Every choice, shortest first.
    pub const ALL: [Self; 4] = [
        Self::Immediately,
        Self::OneMinute,
        Self::FifteenMinutes,
        Self::OneHour,
    ];

    /// What the settings call it, in English.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Immediately => "Immediately",
            Self::OneMinute => "After 1 minute",
            Self::FifteenMinutes => "After 15 minutes",
            Self::OneHour => "After 1 hour",
        }
    }

    fn duration(self) -> Duration {
        match self {
            Self::Immediately => Duration::ZERO,
            Self::OneMinute => Duration::from_mins(1),
            Self::FifteenMinutes => Duration::from_mins(15),
            Self::OneHour => Duration::from_hours(1),
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Immediately => "now",
            Self::OneMinute => "1m",
            Self::FifteenMinutes => "15m",
            Self::OneHour => "1h",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|after| after.key() == key)
    }
}

/// What `lock.conf` keeps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Settings {
    /// The password's Argon2 hash, in the PHC string format.
    hash: Option<String>,
    after: LockAfter,
}

impl Settings {
    fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines() {
            match line.split_once('=') {
                Some(("password", hash)) if !hash.trim().is_empty() => {
                    settings.hash = Some(hash.trim().to_owned());
                }
                Some(("after", key)) => {
                    settings.after = LockAfter::from_key(key.trim()).unwrap_or_default();
                }
                _ => {}
            }
        }
        settings
    }

    fn text(&self) -> String {
        let password = self
            .hash
            .as_ref()
            .map_or_else(String::new, |hash| format!("password={hash}\n"));
        format!("after={}\n{password}", self.after.key())
    }
}

/// The shortest password the lock takes.
pub const SHORTEST_PASSWORD: usize = 4;

/// natizap's lock: a password asked for when natizap opens and after the
/// window has been away a while, kept only as a slow hash. It keeps others
/// using this computer out of the chats; it does not encrypt them.
/// Notifies observers when it locks, unlocks or changes.
pub struct AppLock {
    path: PathBuf,
    settings: Settings,
    locked: bool,
    /// Locks once the window has been away long enough.
    away: Task<()>,
}

impl std::fmt::Debug for AppLock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppLock")
            .field("set", &self.settings.hash.is_some())
            .field("locked", &self.locked)
            .finish_non_exhaustive()
    }
}

impl AppLock {
    /// The lock kept at `path`; locked from the start when it has a
    /// password.
    pub fn new(path: PathBuf, _: &mut Context<Self>) -> Self {
        // Read before the first frame, unlike other settings: read later,
        // the chats would show until it arrived. The file is a few bytes.
        let settings = match std::fs::read_to_string(&path) {
            Ok(text) => Settings::parse(&text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(error) => {
                tracing::error!(%error, "could not read the app lock");
                Settings::default()
            }
        };
        let locked = settings.hash.is_some();
        Self {
            path,
            settings,
            locked,
            away: Task::ready(()),
        }
    }

    /// Whether natizap has a password.
    #[must_use]
    pub fn is_set(&self) -> bool {
        self.settings.hash.is_some()
    }

    /// Whether natizap is locked now.
    #[must_use]
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// How long the window may be away before natizap locks.
    #[must_use]
    pub fn lock_after(&self) -> LockAfter {
        self.settings.after
    }

    /// Changes how long the window may be away before natizap locks.
    pub fn set_lock_after(&mut self, after: LockAfter, cx: &mut Context<Self>) {
        self.settings.after = after;
        self.save(cx);
        cx.notify();
    }

    /// Locks natizap now, if it has a password.
    pub fn lock(&mut self, cx: &mut Context<Self>) {
        if self.is_set() && !self.locked {
            self.locked = true;
            cx.notify();
        }
    }

    /// Tells the lock whether the window is the one in use: away long
    /// enough, natizap locks.
    pub fn set_window_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if active || !self.is_set() || self.locked {
            self.away = Task::ready(());
            return;
        }
        let wait = self.settings.after.duration();
        if wait.is_zero() {
            self.lock(cx);
            return;
        }
        let timer = cx.background_executor().timer(wait);
        self.away = cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, Self::lock);
        });
    }

    /// Whether `password` is natizap's; checked off the UI thread, since
    /// the hash is slow on purpose.
    pub fn check(&self, password: String, cx: &mut Context<Self>) -> Task<bool> {
        let hash = self.settings.hash.clone();
        cx.background_spawn(async move {
            hash.is_some_and(|hash| {
                Argon2::default()
                    .verify_password(password.as_bytes(), hash.as_str())
                    .is_ok()
            })
        })
    }

    /// Unlocks natizap if `password` is its; the task says whether it was.
    pub fn unlock(&mut self, password: String, cx: &mut Context<Self>) -> Task<bool> {
        let checking = self.check(password, cx);
        cx.spawn(async move |this, cx| {
            let right = checking.await;
            if right {
                let _ = this.update(cx, |lock, cx| {
                    lock.locked = false;
                    cx.notify();
                });
            }
            right
        })
    }

    /// Makes `new` natizap's password, if `current` is the one it has now
    /// (none, when it has none); the task says whether it did.
    pub fn set_password(
        &mut self,
        current: Option<String>,
        new: String,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let checking = self.current_matches(current, cx);
        cx.spawn(async move |this, cx| {
            if !checking.await {
                return false;
            }
            let hashing = cx.background_spawn(async move {
                Argon2::default()
                    .hash_password(new.as_bytes())
                    .map(|hash| hash.to_string())
            });
            match hashing.await {
                Ok(hash) => this
                    .update(cx, |lock, cx| {
                        lock.settings.hash = Some(hash);
                        lock.save(cx);
                        cx.notify();
                    })
                    .is_ok(),
                Err(error) => {
                    tracing::error!(%error, "could not hash the new password");
                    false
                }
            }
        })
    }

    /// Takes the password away, if `current` is it; the task says whether
    /// it did.
    pub fn remove_password(&mut self, current: String, cx: &mut Context<Self>) -> Task<bool> {
        let checking = self.check(current, cx);
        cx.spawn(async move |this, cx| {
            if !checking.await {
                return false;
            }
            this.update(cx, |lock, cx| {
                lock.settings.hash = None;
                lock.locked = false;
                lock.save(cx);
                cx.notify();
            })
            .is_ok()
        })
    }

    fn current_matches(&self, current: Option<String>, cx: &mut Context<Self>) -> Task<bool> {
        match current {
            Some(current) => self.check(current, cx),
            None => Task::ready(!self.is_set()),
        }
    }

    fn save(&self, cx: &mut Context<Self>) {
        let (path, text) = (self.path.clone(), self.settings.text());
        cx.background_spawn(async move {
            if let Err(error) = write_private(&path, &text) {
                tracing::error!(%error, "could not save the app lock");
            }
        })
        .detach();
    }
}

/// Writes `text` to `path`, readable by the user alone where the system
/// says who may read what.
fn write_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    let partial = path.with_extension("part");
    std::fs::write(&partial, text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&partial, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_read_back_as_written() {
        let settings = Settings {
            hash: Some("$argon2id$v=19$m=19456,t=2,p=1$c2FsdA$aGFzaA".into()),
            after: LockAfter::FifteenMinutes,
        };
        assert_eq!(Settings::parse(&settings.text()), settings);
        assert_eq!(Settings::parse("after=forever\n"), Settings::default());
    }
}
