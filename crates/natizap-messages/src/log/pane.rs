//! The chats on screen, one per pane: the main one and, beside it, a
//! second, each with what is known of it.

use std::sync::Arc;

use chrono::Local;
use gpui::{App, AppContext as _, Context};
use natizap_protocol::{ChatId, GroupInfo};
use natizap_ui::Tr as _;

use super::{Input, MessageLog, OpenChat, Pinned};
use crate::items::{Item, Members};
use crate::presence::Presence;

/// Where a conversation shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pane {
    /// The window's conversation.
    Main,
    /// A second conversation, beside the first.
    Side,
}

impl Pane {
    /// How many there are.
    pub(crate) const COUNT: usize = 2;

    pub(crate) fn index(self) -> usize {
        match self {
            Self::Main => 0,
            Self::Side => 1,
        }
    }
}

/// The chat a pane shows, and what is known of it.
#[derive(Debug)]
pub(super) struct Thread {
    pub(super) open: OpenChat,
    pub(super) items: Arc<[Item]>,
    pub(super) pinned: Option<Pinned>,
    /// Who runs it and who may write, when it is a group, once known.
    pub(super) group: Option<GroupInfo>,
    /// Whether the person in it, a one-to-one chat, is around.
    pub(super) seen: Presence,
}

impl MessageLog {
    fn thread(&self, pane: Pane) -> Option<&Thread> {
        self.threads[pane.index()].as_ref()
    }

    /// The chat on screen in `pane`, if any.
    #[must_use]
    pub fn open_chat(&self, pane: Pane) -> Option<&OpenChat> {
        self.thread(pane).map(|thread| &thread.open)
    }

    /// The rows `pane` shows.
    pub(crate) fn items(&self, pane: Pane) -> &[Item] {
        self.thread(pane).map_or(&[], |thread| &thread.items)
    }

    /// The rows `pane` shows, to keep.
    pub(crate) fn shared_items(&self, pane: Pane) -> Arc<[Item]> {
        self.thread(pane)
            .map_or_else(|| Arc::from([]), |thread| Arc::clone(&thread.items))
    }

    /// The pinned message of `pane`'s chat, if any.
    pub(crate) fn pinned(&self, pane: Pane) -> Option<&Pinned> {
        self.thread(pane)?.pinned.as_ref()
    }

    /// Who runs `pane`'s group and who may write in it, once known.
    pub(crate) fn group(&self, pane: Pane) -> Option<&GroupInfo> {
        self.thread(pane)?.group.as_ref()
    }

    /// Shows `chat` in `pane` and acknowledges its unread messages.
    pub fn open(&mut self, pane: Pane, chat: OpenChat, cx: &mut Context<Self>) {
        if self.open_chat(pane).is_some_and(|open| open.id == chat.id) {
            return;
        }
        if chat.id.is_group() {
            self.load_group(chat.id.clone(), cx);
        } else {
            // The phone-number address: presence is not sent for LIDs.
            let person = chat
                .addresses
                .iter()
                .find(|address| address.phone_number().is_some())
                .unwrap_or(&chat.id);
            let watching = self.protocol.read(cx).watch_presence(person, cx);
            cx.background_spawn(async move {
                if let Err(error) = watching.await {
                    tracing::debug!(%error, "presence not watched");
                }
            })
            .detach();
        }
        self.threads[pane.index()] = Some(Thread {
            open: chat.clone(),
            items: Arc::from([]),
            pinned: None,
            group: None,
            seen: Presence::default(),
        });
        self.send_input(Input::Open(pane, chat));
        cx.notify();
    }

    /// Closes `pane`'s chat, leaving none there.
    pub fn close(&mut self, pane: Pane, cx: &mut Context<Self>) {
        if self.threads[pane.index()].take().is_none() {
            return;
        }
        self.send_input(Input::Close(pane));
        cx.notify();
    }

    /// Records that `pane`'s chat's notifications were silenced or not.
    pub fn set_muted(&mut self, pane: Pane, muted: bool, cx: &mut Context<Self>) {
        if let Some(thread) = &mut self.threads[pane.index()] {
            thread.open.muted = muted;
            cx.notify();
        }
    }

    /// Whether the person in `pane`'s one-to-one chat is online, typing or
    /// recording, or when they were last seen.
    pub(crate) fn presence_line(&self, pane: Pane, cx: &App) -> Option<String> {
        let thread = self.thread(pane)?;
        let doing = Some(&thread.open)
            .filter(|open| !open.id.is_group())
            .and_then(|open| {
                self.typing
                    .in_chat(&open.addresses)
                    .first()
                    .map(|(_, doing)| *doing)
            });
        thread.seen.label(doing, Local::now(), |text| cx.tr(text))
    }

    /// Shows `pane`'s chat back to the messages sent at `sent_at`, so one
    /// sent then can be gone to.
    pub(crate) fn reach(&self, pane: Pane, sent_at: i64) {
        self.send_input(Input::Reach(pane, sent_at));
    }

    /// The panes showing `chat`.
    pub(super) fn threads_of(&mut self, chat: &ChatId) -> impl Iterator<Item = &mut Thread> {
        self.threads
            .iter_mut()
            .flatten()
            .filter(move |thread| thread.open.id == *chat)
    }

    pub(super) fn load_group(&mut self, chat: ChatId, cx: &mut Context<Self>) {
        let loading = self.protocol.read(cx).group_info(&chat, cx);
        cx.spawn(async move |this, cx| match loading.await {
            Ok(group) => {
                let _ = this.update(cx, |log, cx| {
                    let members = Members {
                        community_admins: if group.community_announcements {
                            group.admins.clone()
                        } else {
                            Vec::new()
                        },
                        phones: group.phones.iter().cloned().collect(),
                        ..Members::default()
                    };
                    // The chat may have closed meanwhile.
                    let mut shown = false;
                    for thread in log.threads_of(&chat) {
                        thread.group = Some(group.clone());
                        shown = true;
                    }
                    if shown {
                        log.send_input(Input::Members(chat, members));
                        cx.notify();
                    }
                });
            }
            Err(error) => tracing::debug!(%error, "group details unavailable"),
        })
        .detach();
    }
}
