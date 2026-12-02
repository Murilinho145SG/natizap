//! Do Not Disturb: no chimes and no notifications, by hand for a while or
//! on a schedule, except from the chats let through.

mod badge;
mod plan;
mod settings;

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use chrono::{Local, NaiveDateTime};
use gpui::{AppContext as _, Context, Task};
use natizap_protocol::ChatId;

pub use badge::FocusBadge;
pub use plan::{Allowed, Clock, Lasting, Schedule};
pub use settings::FocusSettings;

use plan::{Ends, Plan};

/// How often the schedule and the time chosen by hand are looked at again.
const TICK: Duration = Duration::from_secs(20);

/// Whether Do Not Disturb holds, shared by every account. Notifies
/// observers when it starts or ends and when what was chosen changes.
pub struct Focus {
    path: PathBuf,
    plan: Plan,
    /// When it ends, while it holds.
    holds: Option<Ends>,
    _ticking: Task<()>,
}

impl std::fmt::Debug for Focus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Focus")
            .field("holds", &self.holds)
            .finish_non_exhaustive()
    }
}

impl Focus {
    /// Do Not Disturb as chosen in the file at `path`.
    pub fn new(path: PathBuf, cx: &mut Context<Self>) -> Self {
        // Read before the first message is heard: a few lines, and a
        // message chiming through a schedule that holds would be worse.
        let plan = match std::fs::read_to_string(&path) {
            Ok(text) => Plan::parse(&text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Plan::default(),
            Err(error) => {
                tracing::warn!(%error, "could not read the Do Not Disturb settings");
                Plan::default()
            }
        };
        let ticking = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, Focus::tick).is_err() {
                    break;
                }
            }
        });
        Self {
            path,
            holds: plan.holds(now()),
            plan,
            _ticking: ticking,
        }
    }

    /// Whether Do Not Disturb holds now.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.holds.is_some()
    }

    /// When it ends, while it holds; `None` when only turning it off does.
    #[must_use]
    pub fn ends(&self) -> Option<NaiveDateTime> {
        match self.holds? {
            Ends::At(ends) => Some(ends),
            Ends::Never => None,
        }
    }

    /// While Do Not Disturb holds, every chat that gets through it; `None`
    /// while it does not, when every chat does.
    #[must_use]
    pub fn hush(&self) -> Option<HashSet<ChatId>> {
        self.is_on().then(|| {
            self.plan
                .allowed
                .iter()
                .map(|allowed| allowed.chat.clone())
                .collect()
        })
    }

    /// The chats that get through, as they were called when let through.
    #[must_use]
    pub fn allowed(&self) -> &[Allowed] {
        &self.plan.allowed
    }

    /// The weekly schedule.
    #[must_use]
    pub fn schedule(&self) -> Schedule {
        self.plan.schedule
    }

    /// Turns Do Not Disturb on for as long as `lasting` says.
    pub fn turn_on(&mut self, lasting: Lasting, cx: &mut Context<Self>) {
        self.plan.turn_on(lasting, now());
        self.changed(cx);
    }

    /// Turns Do Not Disturb off; when the schedule holds, until its
    /// stretch ends.
    pub fn turn_off(&mut self, cx: &mut Context<Self>) {
        self.plan.turn_off(now());
        self.changed(cx);
    }

    /// Turns it off when on, else on until turned off.
    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.is_on() {
            self.turn_off(cx);
        } else {
            self.turn_on(Lasting::Forever, cx);
        }
    }

    /// Follows `schedule` from now on.
    pub fn set_schedule(&mut self, schedule: Schedule, cx: &mut Context<Self>) {
        self.plan.schedule = schedule;
        self.changed(cx);
    }

    /// Lets `chat`, called `name`, through Do Not Disturb, or stops
    /// letting it through.
    pub fn allow(&mut self, chat: ChatId, name: &str, allowed: bool, cx: &mut Context<Self>) {
        self.plan.allowed.retain(|other| other.chat != chat);
        if allowed {
            self.plan.allowed.push(Allowed {
                chat,
                name: name.to_owned(),
            });
            self.plan
                .allowed
                .sort_by_cached_key(|allowed| allowed.name.to_lowercase());
        }
        self.changed(cx);
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let now = now();
        let expired = self.plan.expire(now);
        let holds = self.plan.holds(now);
        if expired {
            self.save(cx);
        }
        if expired || holds != self.holds {
            self.holds = holds;
            cx.notify();
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.holds = self.plan.holds(now());
        self.save(cx);
        cx.notify();
    }

    fn save(&self, cx: &mut Context<Self>) {
        let (path, text) = (self.path.clone(), self.plan.text());
        cx.background_spawn(async move {
            if let Err(error) = std::fs::write(&path, text) {
                tracing::warn!(%error, "could not keep the Do Not Disturb settings");
            }
        })
        .detach();
    }
}

fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

/// When Do Not Disturb ends, as the badge and the settings say it: the
/// time today, else the day too.
pub(crate) fn until_text(ends: NaiveDateTime, tr: &dyn Fn(&'static str) -> &'static str) -> String {
    let today = now().date();
    let time = ends.format("%H:%M").to_string();
    if ends.date() == today {
        natizap_ui::fill(tr("Until {time}"), &[("time", &time)])
    } else if today.succ_opt() == Some(ends.date()) {
        natizap_ui::fill(tr("Until tomorrow, {time}"), &[("time", &time)])
    } else {
        natizap_ui::fill(
            tr("Until {date}, {time}"),
            &[("date", &ends.format("%d/%m").to_string()), ("time", &time)],
        )
    }
}
