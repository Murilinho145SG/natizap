//! Translates protocol events into status [`Change`]s: posts arriving live
//! and with the history sync, posts deleted, and receipts from people who
//! saw this account's own.

use natizap_protocol::whatsapp_rust::prelude::{Event, EventKind, MessageExt as _, wa};
use natizap_protocol::whatsapp_rust::types::events::InboundMessage;
use natizap_protocol::whatsapp_rust::types::presence::ReceiptType;
use natizap_protocol::whatsapp_rust::wacore_binary::JidExt as _;
use natizap_protocol::{ChatId, Content, ContentKind, StatusLink};

use crate::post::Post;
use crate::store::{Change, Reaction, Viewer};

/// Protocol events status learns from.
pub(crate) const STATUS_EVENTS: &[EventKind] = &[
    EventKind::Messages,
    EventKind::HistorySync,
    EventKind::Receipt,
];

/// Everything `event` says about status updates.
pub(crate) fn changes(event: &Event) -> Vec<Change> {
    match event {
        Event::Messages(batch) => batch.messages.iter().filter_map(live).collect(),
        Event::HistorySync(history) => history.get().map_or_else(Vec::new, |history| {
            history
                .status_v3_messages
                .iter()
                .flat_map(from_history)
                .collect()
        }),
        Event::Receipt(receipt)
            if receipt.source.chat.is_status_broadcast()
                && matches!(receipt.r#type, ReceiptType::Read | ReceiptType::Played) =>
        {
            let viewer = ChatId::new(&receipt.source.sender.to_non_ad().to_string());
            receipt
                .message_ids
                .iter()
                .map(|id| {
                    Change::Viewed(Viewer {
                        id: id.to_string(),
                        viewer: viewer.clone(),
                        seen_at: receipt.timestamp.as_secs(),
                        reaction: None,
                    })
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

fn live(inbound: &InboundMessage) -> Option<Change> {
    let source = &inbound.info.source;
    let by = (!source.is_from_me).then(|| ChatId::new(&source.sender.to_non_ad().to_string()));
    if let Some(reaction) = reaction(&inbound.message, by, inbound.info.timestamp.as_secs()) {
        return Some(reaction);
    }
    if !source.chat.is_status_broadcast() {
        return None;
    }
    let poster = ChatId::new(&source.sender.to_non_ad().to_string());
    let author = Some(inbound.info.push_name.to_string()).filter(|name| !name.is_empty());
    change(
        &inbound.message,
        poster,
        inbound.info.id.to_string(),
        inbound.info.timestamp.as_secs(),
        author,
        source.is_from_me,
        source.is_from_me,
    )
}

/// The reaction to a status `message` is, if it is one, by `by`.
fn reaction(message: &wa::Message, by: Option<ChatId>, sent_at: i64) -> Option<Change> {
    let reaction = message.get_base_message().reaction_message.as_option()?;
    let key = reaction.key.as_option()?;
    // It may come in the reactor's own chat; the key says what it is to.
    if key.remote_jid.as_deref() != Some("status@broadcast") {
        return None;
    }
    Some(Change::Reacted(Reaction {
        id: key.id.clone()?,
        by,
        emoji: reaction.text.clone().filter(|emoji| !emoji.is_empty()),
        at: reaction.sender_timestamp_ms.unwrap_or(sent_at * 1000),
    }))
}

/// A post the phone kept, and what this account reacted to it with.
fn from_history(info: &wa::WebMessageInfo) -> Vec<Change> {
    let reacted = info.reactions.iter().filter_map(|reaction| {
        let mine = reaction.key.as_option()?.from_me.unwrap_or(false);
        mine.then_some(())?;
        Some(Change::Reacted(Reaction {
            id: info.key.as_option()?.id.clone()?,
            by: None,
            emoji: reaction.text.clone().filter(|emoji| !emoji.is_empty()),
            at: reaction.sender_timestamp_ms.unwrap_or(0),
        }))
    });
    post_from_history(info).into_iter().chain(reacted).collect()
}

fn post_from_history(info: &wa::WebMessageInfo) -> Option<Change> {
    let key = info.key.as_option()?;
    let mine = key.from_me.unwrap_or(false);
    let poster = info
        .participant
        .as_deref()
        .or(key.participant.as_deref())
        .map(ChatId::new)?;
    change(
        info.message.as_option()?,
        poster,
        key.id.clone()?,
        info.message_timestamp
            .and_then(|at| i64::try_from(at).ok())
            .unwrap_or(0),
        info.push_name.clone(),
        mine,
        // The phone says which it watched, so they arrive seen.
        mine || seen_on_phone(info),
    )
}

fn seen_on_phone(info: &wa::WebMessageInfo) -> bool {
    use wa::web_message_info::Status;
    info.status_already_viewed.unwrap_or(false)
        || matches!(info.status, Some(Status::READ | Status::PLAYED))
}

/// What `message`, posted by `poster`, changes: a new post, or the poster
/// deleting one.
fn change(
    message: &wa::Message,
    poster: ChatId,
    id: String,
    sent_at: i64,
    author: Option<String>,
    mine: bool,
    seen: bool,
) -> Option<Change> {
    let base = message.get_base_message();
    if let Some(protocol) = base.protocol_message.as_option() {
        use wa::message::protocol_message::Type;
        return (protocol.r#type == Some(Type::REVOKE))
            .then(|| protocol.key.as_option()?.id.clone())
            .flatten()
            .map(|id| Change::Removed { poster, id });
    }
    let content = Content::of(message)?;
    // Status updates are text, photos and videos; the rest has nothing to
    // show here.
    if !matches!(
        content.kind,
        ContentKind::Text | ContentKind::Photo | ContentKind::Video
    ) {
        return None;
    }
    let background = base
        .extended_text_message
        .as_option()
        .and_then(|text| text.background_argb);
    Some(Change::Posted(Box::new(Post {
        poster,
        id,
        sent_at,
        kind: content.kind,
        text: content.text,
        background,
        author,
        media: content.media,
        file: None,
        seen,
        mine,
        reaction: None,
        link: StatusLink::of(message),
    })))
}

#[cfg(test)]
mod tests {
    use natizap_protocol::whatsapp_rust::prelude::MessageField;

    use super::*;

    fn reaction_to(chat: &str, emoji: &str) -> wa::Message {
        let mut key = wa::MessageKey::default();
        key.remote_jid = Some(chat.to_owned());
        key.id = Some("a".into());
        let mut reaction = wa::message::ReactionMessage::default();
        reaction.key = MessageField::some(key);
        reaction.text = Some(emoji.to_owned());
        reaction.sender_timestamp_ms = Some(7);
        let mut message = wa::Message::default();
        message.reaction_message = MessageField::some(reaction);
        message
    }

    fn read(message: &wa::Message) -> Option<Reaction> {
        match reaction(message, None, 1)? {
            Change::Reacted(reaction) => Some(reaction),
            _ => None,
        }
    }

    #[test]
    fn reads_reactions_to_statuses_and_to_nothing_else() {
        let hearted = read(&reaction_to("status@broadcast", "❤️"));
        assert_eq!(hearted.and_then(|r| r.emoji).as_deref(), Some("❤️"));
        let taken_back = read(&reaction_to("status@broadcast", ""));
        assert_eq!(taken_back.map(|r| (r.emoji, r.at)), Some((None, 7)));
        assert_eq!(read(&reaction_to("1@lid", "❤️")), None);
    }
}
