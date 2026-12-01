//! Changing the text of a message this account sent.

use std::sync::Arc;

use gpui::{App, Task};
use whatsapp_rust::prelude::{Client, MessageBuilderExt as _, wa};
use whatsapp_rust::{EditOptions, Jid};

use crate::actions::{self, ActionError};
use crate::{ChatId, Protocol};

/// How long after sending WhatsApp lets a message be edited.
pub const EDITABLE_FOR_SECONDS: i64 = 15 * 60;

impl Protocol {
    /// Puts `text` in place of the text of this account's message
    /// `message_id` in `chat`. WhatsApp refuses edits made more than
    /// [`EDITABLE_FOR_SECONDS`] after sending.
    pub fn edit_text(
        &self,
        chat: &ChatId,
        message_id: String,
        text: String,
        cx: &App,
    ) -> Task<Result<(), ActionError>> {
        let to = match actions::jid(chat) {
            Ok(to) => to,
            Err(error) => return Task::ready(Err(error)),
        };
        self.connection
            .run(cx, move |client| edit_text(client, to, message_id, text))
    }
}

async fn edit_text(
    client: Arc<Client>,
    to: Jid,
    message_id: String,
    text: String,
) -> Result<(), ActionError> {
    client
        .edit_message_raw(
            to,
            message_id,
            wa::Message::text(text),
            EditOptions::default(),
        )
        .await
        .map(drop)
        .map_err(|error| ActionError::Rejected(error.to_string()))
}
