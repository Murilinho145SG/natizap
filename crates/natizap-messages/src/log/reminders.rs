//! Reminders of messages: each waits in the message store, survives a
//! restart, and rings once its time has come, connected or not.

use std::collections::HashSet;
use std::sync::Arc;

use chrono::Local;
use gpui::Context;
use natizap_protocol::ChatId;

use super::{Aside, Input, MessageLog, Pane};
use crate::store::Reminder;

/// A reminder came due: the user asked to be told of a message now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReminderDue {
    /// The chat the message is in.
    pub chat: ChatId,
    /// What the message says, or what it is.
    pub summary: String,
}

/// The reminders waiting, soonest first.
#[derive(Debug, Default)]
pub(super) struct Reminders {
    waiting: Vec<Reminder>,
    /// The ids of the messages they are about, for bubbles to show.
    ids: Arc<HashSet<String>>,
}

impl Reminders {
    pub(super) fn load(&mut self, kept: Vec<Reminder>) {
        self.waiting = kept;
        self.reindex();
    }

    fn reindex(&mut self) {
        self.ids = Arc::new(
            self.waiting
                .iter()
                .map(|reminder| reminder.message_id.clone())
                .collect(),
        );
    }
}

impl MessageLog {
    /// Rings the reminders whose time has come.
    pub(super) fn ring_due(&mut self, cx: &mut Context<Self>) {
        let now = Local::now().timestamp();
        if self
            .reminders
            .waiting
            .first()
            .is_none_or(|reminder| reminder.at > now)
        {
            return;
        }
        let (due, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.reminders.waiting)
            .into_iter()
            .partition(|reminder| reminder.at <= now);
        self.reminders.waiting = waiting;
        self.reminders.reindex();
        for reminder in due {
            self.send_input(Input::Aside(Aside::Unremind(reminder.message_id)));
            cx.emit(ReminderDue {
                chat: reminder.chat,
                summary: reminder.summary,
            });
        }
        cx.notify();
    }

    /// Reminds the user of message `message_id`, in the chat open in
    /// `pane`, at `at` in Unix seconds; `summary` is what the reminder
    /// says of it.
    pub(crate) fn remind(
        &mut self,
        pane: Pane,
        message_id: String,
        summary: String,
        at: i64,
        cx: &mut Context<Self>,
    ) {
        let Some(chat) = self.open_chat(pane).map(|open| open.id.clone()) else {
            return;
        };
        self.reminders
            .waiting
            .retain(|waiting| waiting.message_id != message_id);
        let reminder = Reminder {
            message_id,
            chat,
            summary,
            at,
        };
        self.send_input(Input::Aside(Aside::Remind(reminder.clone())));
        let at = self
            .reminders
            .waiting
            .partition_point(|waiting| waiting.at <= reminder.at);
        self.reminders.waiting.insert(at, reminder);
        self.reminders.reindex();
        cx.notify();
    }

    /// Gives up the reminder of message `message_id`.
    pub(crate) fn forget_reminder(&mut self, message_id: &str, cx: &mut Context<Self>) {
        self.reminders
            .waiting
            .retain(|reminder| reminder.message_id != message_id);
        self.reminders.reindex();
        self.send_input(Input::Aside(Aside::Unremind(message_id.to_owned())));
        cx.notify();
    }

    /// When message `message_id` is to be reminded of, if it is.
    pub(crate) fn reminder_at(&self, message_id: &str) -> Option<i64> {
        self.reminders
            .waiting
            .iter()
            .find(|reminder| reminder.message_id == message_id)
            .map(|reminder| reminder.at)
    }

    /// The ids of the messages with a reminder waiting.
    pub(crate) fn reminded(&self) -> &Arc<HashSet<String>> {
        &self.reminders.ids
    }
}
