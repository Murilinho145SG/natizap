//! Messages and chats made up for tests.

use std::collections::HashMap;

use natizap_protocol::{ChatId, ContentKind};

use crate::authors::Members;
use crate::items::{Item, items};
use crate::message::{Delivery, Message};
use crate::poll::Addons;

/// A text message in a one-to-one chat, its id `id`, sent at `sent_at`.
pub(crate) fn text_message(id: &str, sent_at: i64, from_me: bool, text: &str) -> Message {
    Message {
        chat: ChatId::new("1@s.whatsapp.net"),
        id: id.to_owned(),
        from_me,
        sender: None,
        author: None,
        sent_at,
        kind: ContentKind::Text,
        text: Some(text.into()),
        edited: false,
        deleted: false,
        kept: crate::message::Kept::default(),
        delivery: Delivery::Sent,
        quote: None,
        media: None,
        media_file: None,
        media_poster: None,
        starred: false,
        sender_phone: None,
        extra: None,
        forwarding: None,
        link: None,
        secret: None,
        view_once: None,
    }
}

/// `messages` laid out as a chat with Ana shows them.
pub(crate) fn chat_items(messages: &[Message]) -> Vec<Item> {
    items(
        messages,
        &Addons {
            reactions: &HashMap::new(),
            votes: &HashMap::new(),
        },
        "Ana",
        &Members::default(),
    )
}
