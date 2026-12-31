//! Whether WhatsApp is told this account is online here.
//!
//! WhatsApp takes a linked device that is online for where the user reads,
//! and stops notifying the phone of new messages. So natizap says it is
//! online only while the user is at it, not for as long as it runs.

use std::collections::VecDeque;

use gpui::{App, AsyncApp, Context, Task, WeakEntity};
use whatsapp_rust::prelude::*;
use whatsapp_rust::{Jid, PresenceStatus};

use crate::ChatId;
use crate::actions::{self, ActionError};
use crate::fanout::Fanout;
use crate::protocol::Protocol;

/// How many people, the last ones watched, are asked about again when the
/// user is back: more than there are chats on screen.
const WATCHED: usize = 8;

/// What the user is doing with natizap, and the one task that tells
/// WhatsApp: announcements sent by several could arrive out of order and
/// leave the account online for good.
pub(crate) struct Online {
    in_use: bool,
    /// Who was watched last, the newest at the end.
    watched: VecDeque<Jid>,
    changed: async_channel::Sender<()>,
    _announcing: [Task<()>; 2],
}

impl Online {
    pub(crate) fn new(fanout: &Fanout, cx: &mut Context<Protocol>) -> Self {
        // One waiting change is enough: it announces how things are by then.
        let (changed, waiting) = async_channel::bounded(1);
        // Every connection starts anew, and nothing can be announced before
        // the account's name is known.
        let connects = fanout.subscribe(EventInterest::of(&[
            EventKind::Connected,
            EventKind::SelfPushNameUpdated,
        ]));
        let reconnected = changed.clone();
        let connects = cx.spawn(async move |_, _| {
            while connects.recv().await.is_ok() {
                let _ = reconnected.try_send(());
            }
        });
        let announcing = cx.spawn(async move |this, cx| {
            while waiting.recv().await.is_ok() {
                announce(&this, cx).await;
            }
        });
        Self {
            in_use: false,
            watched: VecDeque::new(),
            changed,
            _announcing: [connects, announcing],
        }
    }

    fn watch(&mut self, person: Jid) {
        self.watched.retain(|watched| *watched != person);
        self.watched.push_back(person);
        if self.watched.len() > WATCHED {
            self.watched.pop_front();
        }
    }
}

/// Tells WhatsApp whether the account is online here, as it is now, and once
/// online asks again about the people watched: what they did meanwhile was
/// not told.
async fn announce(protocol: &WeakEntity<Protocol>, cx: &mut AsyncApp) {
    let Ok(announced) = protocol.update(cx, |protocol, cx| {
        let (status, watched) = if protocol.online.in_use {
            (PresenceStatus::Available, protocol.online.watched.clone())
        } else {
            (PresenceStatus::Unavailable, VecDeque::new())
        };
        protocol.connection.run(cx, move |client| async move {
            let presence = client.presence();
            presence.set(status).await.map_err(rejected)?;
            for person in watched {
                presence.subscribe(person).await.map_err(rejected)?;
            }
            Ok(())
        })
    }) else {
        return;
    };
    if let Err(error) = announced.await {
        // Said again once connected, or once the name is known.
        tracing::debug!(%error, "presence not announced");
    }
}

fn rejected(error: impl std::fmt::Display) -> ActionError {
    ActionError::Rejected(error.to_string())
}

impl Protocol {
    /// Tells whether the user is at natizap with this account on screen.
    /// While they are, their contacts see them online and their phone stays
    /// quiet; otherwise the phone notifies them as usual. Not in use until
    /// told so.
    pub fn set_in_use(&mut self, in_use: bool) {
        if self.online.in_use != in_use {
            self.online.in_use = in_use;
            // Full means a change is already waiting to be announced.
            let _ = self.online.changed.try_send(());
        }
    }

    /// Asks to hear when `chat`'s person comes online, leaves, types or
    /// records, as presence and chat presence events. WhatsApp only tells
    /// devices that are online themselves, so only while natizap is in use.
    pub fn watch_presence(&mut self, chat: &ChatId, cx: &App) -> Task<Result<(), ActionError>> {
        let jid = match actions::jid(chat) {
            Ok(jid) => jid,
            Err(error) => return Task::ready(Err(error)),
        };
        self.online.watch(jid.clone());
        self.connection.run(cx, move |client| async move {
            client.presence().subscribe(jid).await.map_err(rejected)
        })
    }
}
