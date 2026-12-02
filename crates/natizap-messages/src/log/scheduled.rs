//! Sending messages later: each waits in the message store, survives a
//! restart, and goes out once its time has come and natizap is connected.
//! The same clock rings the reminders.

use std::path::PathBuf;
use std::time::Duration;

use chrono::Local;
use gpui::{AppContext as _, Context, Task};

use super::Pane;
use super::backlog::read;
use super::{Aside, Input, MessageLog};
use crate::store::{MessageStore, Scheduled};

/// How often due messages are looked for: close enough to the minute
/// asked for.
const LOOK_EVERY: Duration = Duration::from_secs(15);

/// The messages waiting to go out.
#[derive(Debug, Default)]
pub(super) struct Schedule {
    waiting: Vec<Scheduled>,
    /// Connected at least once: before, a message would only fail.
    online: bool,
}

impl MessageLog {
    /// Reads the messages and reminders kept from before, then sends or
    /// rings each as its time comes, for as long as the log lives.
    pub(super) fn run_schedule(path: PathBuf, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let (kept, reminders) = cx
                .background_spawn(async move {
                    (
                        read(&path, MessageStore::all_scheduled),
                        read(&path, MessageStore::all_reminders),
                    )
                })
                .await;
            if this
                .update(cx, |log, cx| {
                    log.schedule.waiting = kept;
                    log.reminders.load(reminders);
                    log.ring_due(cx);
                    cx.notify();
                })
                .is_err()
            {
                return;
            }
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                let rung = this.update(cx, |log, cx| {
                    log.send_due(cx);
                    log.ring_due(cx);
                });
                if rung.is_err() {
                    break;
                }
            }
        })
    }

    /// The connection is up: what came due meanwhile goes now.
    pub(super) fn schedule_online(&mut self, cx: &mut Context<Self>) {
        self.schedule.online = true;
        self.send_due(cx);
    }

    fn send_due(&mut self, cx: &mut Context<Self>) {
        if !self.schedule.online {
            return;
        }
        let now = Local::now().timestamp();
        let (due, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.schedule.waiting)
            .into_iter()
            .partition(|scheduled| scheduled.at <= now);
        self.schedule.waiting = waiting;
        for scheduled in due {
            self.send_input(Input::Aside(Aside::Unschedule(scheduled.id)));
            let sending = self.send_to(scheduled.chat, scheduled.text, cx);
            cx.background_spawn(async move {
                if let Err(error) = sending.await {
                    tracing::warn!(%error, "scheduled message not sent");
                }
            })
            .detach();
        }
        cx.notify();
    }

    /// Sends `text` to the open chat at `at`, in Unix seconds.
    pub(crate) fn schedule(&mut self, pane: Pane, text: String, at: i64, cx: &mut Context<Self>) {
        let Some(chat) = self.open_chat(pane).map(|open| open.id.clone()) else {
            return;
        };
        let scheduled = Scheduled {
            id: self.next_local_id(),
            chat,
            text,
            at,
        };
        self.send_input(Input::Aside(Aside::Schedule(scheduled.clone())));
        let at = self
            .schedule
            .waiting
            .partition_point(|waiting| waiting.at <= scheduled.at);
        self.schedule.waiting.insert(at, scheduled);
        cx.notify();
    }

    /// Gives up the scheduled message `id`.
    pub(crate) fn unschedule(&mut self, id: &str, cx: &mut Context<Self>) {
        self.schedule.waiting.retain(|scheduled| scheduled.id != id);
        self.send_input(Input::Aside(Aside::Unschedule(id.to_owned())));
        cx.notify();
    }

    /// The messages waiting to go to the open chat, soonest first.
    pub(crate) fn scheduled_here(&self, pane: Pane) -> Vec<&Scheduled> {
        let Some(open) = self.open_chat(pane) else {
            return Vec::new();
        };
        self.schedule
            .waiting
            .iter()
            .filter(|scheduled| {
                open.addresses.contains(&scheduled.chat) || open.id == scheduled.chat
            })
            .collect()
    }
}
