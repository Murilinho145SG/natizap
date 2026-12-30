//! The tags members of a group set for themselves, shown beside their
//! names. The server sends them with the group, so those set before this
//! device was linked come too; changes arrive as messages.

use gpui::{App, Task};
use whatsapp_rust::wacore::iq::groups::GroupParticipantDetails;
use whatsapp_rust::waproto::whatsapp as wa;

use crate::{ActionError, ChatId, Protocol};

/// The most characters a tag may have, as the phone limits it.
pub const MEMBER_TAG_LIMIT: usize = 30;

/// A tag a member set for themselves in a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberTag {
    /// What it says; empty once cleared.
    pub text: String,
    /// When it was set or cleared, in Unix seconds.
    pub set_at: i64,
}

impl MemberTag {
    /// The tag a message or the history says a member has.
    #[must_use]
    pub fn of(label: &wa::MemberLabel) -> Self {
        Self {
            text: label.label.clone().unwrap_or_default(),
            set_at: label.label_timestamp.unwrap_or_default(),
        }
    }

    /// What the newest of `told` says, unless it was cleared: a member goes
    /// by several addresses, and may have been told of under each.
    #[must_use]
    pub fn newest<'a>(told: impl IntoIterator<Item = Option<&'a Self>>) -> Option<String> {
        told.into_iter()
            .flatten()
            .max_by_key(|tag| tag.set_at)
            .map(|tag| tag.text.clone())
            .filter(|text| !text.trim().is_empty())
    }

    /// The tag the server says a member has, if it says.
    pub(crate) fn told(details: &GroupParticipantDetails) -> Option<Self> {
        Some(Self {
            text: details.participant_label.as_ref()?.to_string(),
            set_at: details
                .participant_label_mtime
                .and_then(|at| i64::try_from(at).ok())
                .unwrap_or_default(),
        })
    }
}

impl Protocol {
    /// Sets this account's tag in group `chat`, or clears it when `tag` is
    /// empty.
    pub fn set_member_tag(
        &self,
        chat: &ChatId,
        tag: String,
        cx: &App,
    ) -> Task<Result<(), ActionError>> {
        self.on_group(chat, cx, |client, group| async move {
            client
                .groups()
                .update_member_label(group, tag)
                .await
                .map_err(|error| ActionError::Rejected(error.to_string()))
        })
    }
}
