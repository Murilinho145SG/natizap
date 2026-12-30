//! The tags members of a group set for themselves, for the group's
//! profile to show and change.

use std::collections::HashMap;

use chrono::Local;
use gpui::{App, AppContext as _, Task};
use natizap_protocol::{ChatId, GroupInfo, MemberTag};

use super::{Input, MessageLog};
use crate::message::{MessageChange, Tagged};
use crate::store::MessageStore;

impl MessageLog {
    /// The tags kept of the members of group `chat`, by every address each
    /// was told under; an empty one was cleared. Read off the UI thread.
    pub fn member_tags(&self, chat: &ChatId, cx: &App) -> Task<HashMap<ChatId, MemberTag>> {
        let (path, chat) = (self.store_path.clone(), chat.clone());
        cx.background_spawn(async move {
            MessageStore::open(&path)
                .and_then(|store| store.member_tags(&[chat]))
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, "could not read a group's tags");
                    HashMap::new()
                })
        })
    }

    /// This account set its tag in group `chat` to `text`, or cleared it
    /// when empty.
    pub fn own_tag_set(&self, chat: ChatId, text: String, cx: &App) {
        let tag = MemberTag {
            text,
            set_at: Local::now().timestamp(),
        };
        self.send_input(Input::from(MessageChange::Tagged {
            chat,
            tags: vec![Tagged {
                person: self.protocol.read(cx).own_addresses(),
                tag,
            }],
        }));
    }

    /// Keeps the tags the server says the members of `group` have.
    pub(super) fn keep_tags(&self, chat: ChatId, group: &GroupInfo) {
        let tags: Vec<Tagged> = group
            .members
            .iter()
            .filter_map(|member| {
                Some(Tagged {
                    person: std::iter::once(member.address.clone())
                        .chain(member.phone.clone())
                        .collect(),
                    tag: member.tag.clone()?,
                })
            })
            .collect();
        if !tags.is_empty() {
            self.send_input(Input::from(MessageChange::Tagged { chat, tags }));
        }
    }
}
