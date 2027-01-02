//! Translates protocol events into [`MessageChange`]s.

use natizap_protocol::whatsapp_rust::prelude::{Event, EventKind, MessageExt as _, wa};
use natizap_protocol::whatsapp_rust::types::events::{
    InboundMessage, UnavailableType, UndecryptableMessage,
};
use natizap_protocol::whatsapp_rust::types::message::MessageSource;
use natizap_protocol::whatsapp_rust::types::presence::ReceiptType;
use natizap_protocol::whatsapp_rust::wacore::types::wire_enums::EncMediaType;
use natizap_protocol::{
    ChatId, Content, ContentKind, MediaCopy, MemberTag, MissedCall, Ringing, SealedVote,
};

use crate::log::calls::missed_message;
use crate::message::{Delivery, Message, MessageChange, PinSpan, Tagged, ViewOnce};

mod history;

use history::history_changes;

/// Protocol events the message store learns from, besides the calls
/// [`Ringing`] follows.
const MESSAGE_EVENTS: &[EventKind] = &[
    EventKind::HistorySync,
    EventKind::Messages,
    EventKind::Receipt,
    EventKind::ServerAck,
    EventKind::LoggedOut,
    EventKind::StarUpdate,
    EventKind::UndecryptableMessage,
];

/// Translates protocol events, following calls between them to mark the
/// ones nobody answered.
#[derive(Debug)]
pub(crate) struct Sync {
    ringing: Ringing,
}

impl Sync {
    pub(crate) fn new(ringing: Ringing) -> Self {
        Self { ringing }
    }

    /// Every event kind [`Sync::changes`] reads.
    pub(crate) fn events() -> Vec<EventKind> {
        MESSAGE_EVENTS
            .iter()
            .chain(Ringing::EVENTS)
            .copied()
            .collect()
    }

    /// Everything `event` says about messages.
    pub(crate) fn changes(&mut self, event: &Event) -> Vec<MessageChange> {
        match self.ringing.hear(event) {
            Some(missed) => vec![missed_call(missed)],
            None => changes(event),
        }
    }
}

/// A call nobody answered, as a message in its chat.
fn missed_call(call: MissedCall) -> MessageChange {
    MessageChange::Received(missed_message(
        call.chat,
        call.id,
        call.caller,
        call.at,
        call.video,
    ))
}

/// Everything `event` says about messages, calls aside.
fn changes(event: &Event) -> Vec<MessageChange> {
    match event {
        Event::HistorySync(history) => history_changes(history),
        Event::Messages(batch) => batch.messages.iter().filter_map(live_change).collect(),
        Event::Receipt(receipt) => {
            let delivery = match receipt.r#type {
                ReceiptType::Delivered => Delivery::Delivered,
                ReceiptType::Read | ReceiptType::Played => Delivery::Read,
                // Receipts about this account's own reading, retries and
                // errors say nothing about where a sent message is.
                _ => return Vec::new(),
            };
            let ids: Vec<String> = receipt
                .message_ids
                .iter()
                .map(ToString::to_string)
                .collect();
            tracing::debug!(?ids, ?delivery, "receipt");
            vec![MessageChange::Progressed {
                ids,
                delivery,
                by: ChatId::new(&receipt.source.sender.to_string()),
                at: receipt.timestamp.as_secs(),
            }]
        }
        Event::ServerAck(ack) if ack.class.as_deref() == Some("message") && ack.error.is_none() => {
            ack.timestamp
                .map(|at| MessageChange::Stamped {
                    id: ack.id.clone(),
                    at: at.as_secs(),
                })
                .into_iter()
                .collect()
        }
        Event::StarUpdate(update) => vec![MessageChange::Starred {
            message_id: update.message_id.clone(),
            starred: update.action.starred.unwrap_or(false),
        }],
        Event::UndecryptableMessage(unavailable) => {
            kept_on_phone(unavailable).into_iter().collect()
        }
        _ => Vec::new(),
    }
}

fn live_change(inbound: &InboundMessage) -> Option<MessageChange> {
    let source = &inbound.info.source;
    let chat = ChatId::new(&source.chat.to_string());
    let base = inbound.message.get_base_message();

    if let Some(reaction) = base.reaction_message.as_option() {
        return Some(MessageChange::Reacted {
            chat,
            message_id: reaction.key.as_option()?.id.clone()?,
            reactor: (!source.is_from_me).then(|| ChatId::new(&source.sender.to_string())),
            emoji: reaction.text.clone(),
        });
    }

    if let Some(vote) = SealedVote::of(inbound) {
        return Some(MessageChange::VoteArrived(vote));
    }

    if let Some(pin) = base.pin_in_chat_message.as_option() {
        use wa::message::pin_in_chat_message::Type;
        let message_id = pin.key.as_option()?.id.clone()?;
        let pin = match pin.r#type? {
            Type::PinForAll => {
                // The pin lasts from when it was sent for the length its
                // sender chose; 7 days is WhatsApp's default.
                let at = pin.sender_timestamp_ms.unwrap_or_default() / 1000;
                let length = inbound
                    .message
                    .message_context_info
                    .as_option()
                    .and_then(|context| context.message_add_on_duration_in_secs)
                    .unwrap_or(7 * 86_400);
                Some(PinSpan {
                    at,
                    until: at + i64::from(length),
                })
            }
            Type::UnpinForAll => None,
            // Unknown, or a kind added later: not a pin natizap can follow.
            _ => return None,
        };
        return Some(MessageChange::Pinned { message_id, pin });
    }

    if let Some(protocol) = base.protocol_message.as_option() {
        use wa::message::protocol_message::Type;
        if protocol.r#type == Some(Type::GROUP_MEMBER_LABEL_CHANGE) {
            return retagged(chat, source, protocol.member_label.as_option()?);
        }
        let id = protocol.key.as_option()?.id.clone()?;
        return match protocol.r#type? {
            Type::REVOKE => Some(MessageChange::Deleted { chat, id }),
            Type::MESSAGE_EDIT => {
                let text = protocol
                    .edited_message
                    .as_option()
                    .and_then(Content::of)?
                    .text;
                Some(MessageChange::Edited {
                    chat,
                    id,
                    text,
                    at: inbound.info.timestamp.as_secs(),
                })
            }
            _ => None,
        };
    }

    let id = inbound.info.id.to_string();
    let (content, pairing) = read(&inbound.message, &id)?;
    let in_group = source.is_group && !source.is_from_me;
    Some(filed(
        pairing,
        Message {
            chat,
            id,
            from_me: source.is_from_me,
            sender: in_group.then(|| ChatId::new(&source.sender.to_string())),
            author: in_group
                .then(|| inbound.info.push_name.to_string())
                .filter(|name| !name.is_empty()),
            sent_at: inbound.info.timestamp.as_secs(),
            kind: content.kind,
            text: content.text,
            quote: content.quote,
            media: content.media,
            extra: content.extra,
            forwarding: content.forwarding,
            link: content.link,
            secret: content.secret,
            view_once: view_once(content.view_once, source.is_from_me),
            media_file: None,
            media_poster: None,
            starred: false,
            sender_phone: in_group
                .then_some(source.sender_alt.as_ref())
                .flatten()
                .map(|alt| ChatId::new(&alt.to_string()))
                .filter(|alt| alt.phone_number().is_some()),
            edited: false,
            deleted: false,
            kept: crate::message::Kept::default(),
            delivery: Delivery::Sent,
        },
    ))
}

/// `label`, which the message's sender put on themselves in group `chat`.
fn retagged(
    chat: ChatId,
    source: &MessageSource,
    label: &wa::MemberLabel,
) -> Option<MessageChange> {
    let person = std::iter::once(&source.sender)
        .chain(source.sender_alt.as_ref())
        .map(|jid| ChatId::new(&jid.to_string()))
        .collect();
    let tag = MemberTag::of(label);
    chat.is_group().then(|| MessageChange::Tagged {
        chat,
        tags: vec![Tagged { person, tag }],
    })
}

/// Which message a photo or video is another copy of, and whether it is the
/// better one.
type Pairing = (String, bool);

/// What `message`, whose id is `id`, shows, and its [`Pairing`] when it is
/// another copy of a photo or video.
fn read(message: &wa::Message, id: &str) -> Option<(Content, Option<Pairing>)> {
    match MediaCopy::of(message, id) {
        Some(copy) => Some((copy.content, Some((copy.original, copy.better)))),
        None => Content::of(message).map(|content| (content, None)),
    }
}

/// `message` as it is filed: on its own, or in the place of the one it is a
/// copy of.
fn filed(pairing: Option<Pairing>, message: Message) -> MessageChange {
    match pairing {
        Some((original, better)) => MessageChange::Copied {
            original,
            better,
            copy: message,
        },
        None => MessageChange::Received(message),
    }
}

/// Where a message that opens only once starts out: one sent from this
/// account never opens here.
fn view_once(view_once: bool, from_me: bool) -> Option<ViewOnce> {
    view_once.then_some(if from_me {
        ViewOnce::Sent
    } else {
        ViewOnce::Sealed
    })
}

/// A view-once message WhatsApp keeps for the phone: linked devices get
/// only word that it came, and what kind it is.
fn kept_on_phone(unavailable: &UndecryptableMessage) -> Option<MessageChange> {
    if unavailable.unavailable_type != UnavailableType::ViewOnce {
        return None;
    }
    let info = &unavailable.info;
    let source = &info.source;
    let kind = match info.media_type {
        Some(EncMediaType::Video | EncMediaType::Ptv | EncMediaType::Gif) => ContentKind::Video,
        Some(EncMediaType::Ptt | EncMediaType::Audio) => ContentKind::VoiceMessage,
        _ => ContentKind::Photo,
    };
    let in_group = source.is_group && !source.is_from_me;
    Some(MessageChange::Received(Message {
        chat: ChatId::new(&source.chat.to_string()),
        id: info.id.to_string(),
        from_me: source.is_from_me,
        sender: in_group.then(|| ChatId::new(&source.sender.to_string())),
        author: in_group
            .then(|| info.push_name.to_string())
            .filter(|name| !name.is_empty()),
        sent_at: info.timestamp.as_secs(),
        kind,
        text: None,
        quote: None,
        media: None,
        extra: None,
        forwarding: None,
        link: None,
        secret: None,
        view_once: Some(if source.is_from_me {
            ViewOnce::Sent
        } else {
            ViewOnce::OnPhone
        }),
        media_file: None,
        media_poster: None,
        starred: false,
        sender_phone: None,
        edited: false,
        deleted: false,
        kept: crate::message::Kept::default(),
        delivery: Delivery::Sent,
    }))
}

#[cfg(test)]
mod tests {
    use natizap_protocol::whatsapp_rust::types::events::{Receipt, ServerAck};

    use super::*;

    fn receipt(r#type: ReceiptType) -> Event {
        Event::Receipt(
            Receipt::builder()
                .source(MessageSource::default())
                .message_ids(vec!["3EB0A".into(), "3EB0B".into()])
                .timestamp(natizap_protocol::whatsapp_rust::time::now_utc())
                .r#type(r#type)
                .offline(false)
                .build(),
        )
    }

    #[test]
    fn delivery_and_read_receipts_move_sent_messages_forward() {
        let progress = |r#type| -> Vec<(Vec<String>, Delivery)> {
            changes(&receipt(r#type))
                .into_iter()
                .filter_map(|change| match change {
                    MessageChange::Progressed { ids, delivery, .. } => Some((ids, delivery)),
                    _ => None,
                })
                .collect()
        };
        let ids = vec!["3EB0A".to_owned(), "3EB0B".to_owned()];
        assert_eq!(
            progress(ReceiptType::Delivered),
            [(ids.clone(), Delivery::Delivered)]
        );
        assert_eq!(progress(ReceiptType::Read), [(ids, Delivery::Read)]);
        assert_eq!(changes(&receipt(ReceiptType::ReadSelf)), []);
    }

    #[test]
    fn a_member_changing_their_tag_is_known_by_every_address() {
        let label = wa::MemberLabel::default();
        let source = MessageSource {
            sender: "5@lid".parse().unwrap_or_default(),
            sender_alt: "5511900000000@s.whatsapp.net".parse().ok(),
            ..MessageSource::default()
        };
        let person = vec![
            ChatId::new("5@lid"),
            ChatId::new("5511900000000@s.whatsapp.net"),
        ];
        let tag = MemberTag::of(&label);
        assert_eq!(
            retagged(ChatId::new("1@g.us"), &source, &label),
            Some(MessageChange::Tagged {
                chat: ChatId::new("1@g.us"),
                tags: vec![Tagged { person, tag }],
            })
        );
    }

    #[test]
    fn takes_whatsapps_time_only_from_messages_it_accepted() {
        let at = natizap_protocol::whatsapp_rust::time::now_utc();
        let answer = |class: &str, error: Option<String>| {
            changes(&Event::ServerAck(
                ServerAck::builder()
                    .id("3EB0A".into())
                    .maybe_class(Some(class.into()))
                    .maybe_timestamp(Some(at))
                    .maybe_error(error)
                    .build(),
            ))
        };
        assert_eq!(
            answer("message", None),
            [MessageChange::Stamped {
                id: "3EB0A".into(),
                at: at.as_secs()
            }]
        );
        assert_eq!(answer("message", Some("479".into())), []);
        assert_eq!(answer("receipt", None), []);
    }

    #[test]
    fn subscribes_to_the_events_it_translates() {
        // Translating an event is useless if the subscription never asks
        // for it.
        assert!(MESSAGE_EVENTS.contains(&receipt(ReceiptType::Read).kind()));
    }
}
