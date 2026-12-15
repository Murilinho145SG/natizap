//! Going back past the messages a chat shows: the next ones kept on this
//! computer as the list reaches its top, then, once there are no more,
//! those the phone still has, asked for with a click.

use std::sync::Arc;
use std::time::Duration;

use gpui::{Context, SharedString};
use natizap_protocol::ChatId;

use super::pane::Thread;
use super::{Input, MessageLog, Pane};
use crate::items::Item;

/// Where a chat's messages before those it shows are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Older {
    /// Kept on this computer: shown on the way back.
    #[default]
    Stored,
    /// Not here: only the phone may still have them.
    OnPhone,
}

/// What going further back in a chat would do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Earlier {
    /// Show more of the messages kept here.
    Stored,
    /// Ask the phone for more.
    OnPhone,
    /// The phone was asked and has not answered yet.
    Asking,
}

/// How long the phone has to answer before it can be asked again: it may
/// be off, or have nothing older to send, and then it never answers.
const PHONE_WAIT: Duration = Duration::from_secs(20);

/// What was asked for, and the oldest message shown when it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GoingBack {
    asked: Older,
    oldest: Option<SharedString>,
}

impl Thread {
    /// Settles a request for older messages once the rows read again show
    /// them: the store's at once, the phone's only once a message older
    /// than the oldest shown arrived.
    pub(super) fn settle_going_back(&mut self) {
        let done = self.going_back.as_ref().is_some_and(|going| {
            going.asked == Older::Stored || going.oldest != oldest_shown(&self.items)
        });
        if done {
            self.going_back = None;
        }
    }
}

impl MessageLog {
    /// What going further back in `pane`'s chat would do now.
    pub(crate) fn earlier(&self, pane: Pane) -> Option<Earlier> {
        let thread = self.threads.get(&pane)?;
        Some(match (&thread.going_back, thread.older) {
            (
                Some(GoingBack {
                    asked: Older::OnPhone,
                    ..
                }),
                _,
            ) => Earlier::Asking,
            (_, Older::Stored) => Earlier::Stored,
            (_, Older::OnPhone) => Earlier::OnPhone,
        })
    }

    /// Shows `pane`'s chat further back: the next messages kept here, or
    /// else those the phone sends when asked. Asking again while the last
    /// request is under way does nothing.
    pub(crate) fn go_back(&mut self, pane: Pane, cx: &mut Context<Self>) {
        let Some(thread) = self.threads.get_mut(&pane) else {
            return;
        };
        if thread.going_back.is_some() {
            return;
        }
        let going = GoingBack {
            asked: thread.older,
            oldest: oldest_shown(&thread.items),
        };
        thread.going_back = Some(going.clone());
        self.send_input(Input::Older(pane));
        if going.asked == Older::OnPhone {
            wait_for_phone(pane, going, cx);
        }
        cx.notify();
    }

    /// Asks the phone for a chat's messages before the oldest kept here,
    /// the chat named by every one of its `addresses`, whether it is open
    /// or not; panes showing it say the phone was asked until they come.
    pub fn ask_phone_for_earlier(&mut self, addresses: Arc<[ChatId]>, cx: &mut Context<Self>) {
        let showing: Vec<(Pane, GoingBack)> = self
            .threads
            .iter_mut()
            .filter(|(_, thread)| {
                thread.going_back.is_none()
                    && addresses
                        .iter()
                        .any(|address| thread.open.addresses.contains(address))
            })
            .map(|(pane, thread)| {
                let going = GoingBack {
                    asked: Older::OnPhone,
                    oldest: oldest_shown(&thread.items),
                };
                thread.going_back = Some(going.clone());
                (*pane, going)
            })
            .collect();
        for (pane, going) in showing {
            wait_for_phone(pane, going, cx);
        }
        self.send_input(Input::FromPhone(addresses));
        cx.notify();
    }

    /// The phone could not be asked for `chat`'s older messages: the user
    /// may ask again at once rather than wait for an answer never coming.
    pub(super) fn phone_refused(&mut self, chat: &ChatId, cx: &mut Context<Self>) {
        for thread in self.threads.values_mut() {
            let asked_phone = thread
                .going_back
                .as_ref()
                .is_some_and(|going| going.asked == Older::OnPhone);
            if asked_phone && thread.open.addresses.contains(chat) {
                thread.going_back = None;
                cx.notify();
            }
        }
    }
}

/// Lets `pane` ask again once the phone had its time to answer `going`
/// and did not.
fn wait_for_phone(pane: Pane, going: GoingBack, cx: &mut Context<MessageLog>) {
    cx.spawn(async move |log, cx| {
        cx.background_executor().timer(PHONE_WAIT).await;
        let _ = log.update(cx, |log, cx| {
            let Some(thread) = log.threads.get_mut(&pane) else {
                return;
            };
            if thread.going_back.as_ref() == Some(&going) {
                thread.going_back = None;
                cx.notify();
            }
        });
    })
    .detach();
}

fn oldest_shown(items: &[Item]) -> Option<SharedString> {
    items.iter().find_map(|item| match item {
        Item::Bubble(bubble) => Some(bubble.id.clone()),
        Item::Day(_) => None,
    })
}
