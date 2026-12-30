//! Translates protocol events into [`MessageChange`]s.

use natizap_protocol::whatsapp_rust::prelude::{Event, EventKind, MessageExt as _, wa};
use natizap_protocol::whatsapp_rust::types::events::{
    InboundMessage, LazyHistorySync, UnavailableType, UndecryptableMessage,
};
use natizap_protocol::whatsapp_rust::types::presence::ReceiptType;
use natizap_protocol::whatsapp_rust::wacore::types::wire_enums::EncMediaType;
use natizap_protocol::{
    ChatId, Content, ContentKind, Extra, MediaCopy, MissedCall, Ringing, SealedVote,
};

use crate::log::calls::missed_message;
use crate::message::{Delivery, Message, MessageChange, ViewOnce};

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
        let until = match pin.r#type? {
            Type::PinForAll => {
                // The pin lasts from when it was sent for the length its
                // sender chose; 7 days is WhatsApp's default.
                let since = pin.sender_timestamp_ms.unwrap_or_default() / 1000;
                let length = inbound
                    .message
                    .message_context_info
                    .as_option()
                    .and_then(|context| context.message_add_on_duration_in_secs)
                    .unwrap_or(7 * 86_400);
                Some(since + i64::from(length))
            }
            Type::UnpinForAll => None,
            // Unknown, or a kind added later: not a pin natizap can follow.
            _ => return None,
        };
        return Some(MessageChange::Pinned { message_id, until });
    }

    if let Some(protocol) = base.protocol_message.as_option() {
        use wa::message::protocol_message::Type;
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

fn history_delivery(info: &wa::WebMessageInfo) -> Delivery {
    use wa::web_message_info::Status;
    match info.status {
        Some(Status::DELIVERY_ACK) => Delivery::Delivered,
        Some(Status::READ | Status::PLAYED) => Delivery::Read,
        _ => Delivery::Sent,
    }
}

fn history_changes(history: &LazyHistorySync) -> Vec<MessageChange> {
    let (sync_type, request) = (history.sync_type(), history.peer_data_request_session_id());
    let Some(history) = history.get() else {
        tracing::warn!("could not decode a history sync chunk");
        return Vec::new();
    };
    tracing::info!(
        sync_type,
        request,
        conversations = history.conversations.len(),
        messages = history
            .conversations
            .iter()
            .map(|conversation| conversation.messages.len())
            .sum::<usize>(),
        "history sync arrived"
    );
    history
        .conversations
        .iter()
        .flat_map(conversation_changes)
        .collect()
}

/// What the history says about one chat. The phone lists its messages
/// newest first; they are filed as they were sent, which is what orders
/// those of the same second.
fn conversation_changes(conversation: &wa::Conversation) -> Vec<MessageChange> {
    let chat = ChatId::new(&conversation.id);
    conversation
        .messages
        .iter()
        .rev()
        .filter_map(|entry| entry.message.as_option())
        .flat_map(|info| history_message(&chat, info))
        .collect()
}

fn history_message(chat: &ChatId, info: &wa::WebMessageInfo) -> Vec<MessageChange> {
    let Some(id) = info.key.as_option().and_then(|key| key.id.clone()) else {
        return Vec::new();
    };
    let reactions = info.reactions.iter().filter_map(|reaction| {
        let key = reaction.key.as_option()?;
        let reactor = if key.from_me.unwrap_or(false) {
            None
        } else {
            Some(
                key.participant
                    .as_deref()
                    .map_or_else(|| chat.clone(), ChatId::new),
            )
        };
        Some(MessageChange::Reacted {
            chat: chat.clone(),
            message_id: id.clone(),
            reactor,
            emoji: reaction.text.clone(),
        })
    });
    let content = history_content(chat, info);
    let votes = history_votes(chat, &id, info, content.as_ref());
    // The phone marks the messages it starred in the history too.
    let star = info
        .starred
        .unwrap_or(false)
        .then(|| MessageChange::Starred {
            message_id: id.clone(),
            starred: true,
        });
    content
        .into_iter()
        .chain(reactions)
        .chain(votes)
        .chain(star)
        .collect()
}

/// The votes the phone kept with a poll in the history, already opened.
fn history_votes(
    chat: &ChatId,
    poll_id: &str,
    info: &wa::WebMessageInfo,
    poll: Option<&MessageChange>,
) -> Vec<MessageChange> {
    let Some(MessageChange::Received(Message {
        extra: Some(Extra::Poll(poll)),
        ..
    })) = poll
    else {
        return Vec::new();
    };
    info.poll_updates
        .iter()
        .filter_map(|update| {
            let key = update.poll_update_message_key.as_option()?;
            let vote = update.vote.as_option()?;
            Some(MessageChange::Voted {
                poll_id: poll_id.to_owned(),
                voter: (!key.from_me.unwrap_or(false)).then(|| {
                    key.participant
                        .as_deref()
                        .map_or_else(|| chat.clone(), ChatId::new)
                }),
                options: poll.chosen(&vote.selected_options),
                cast_at: update.sender_timestamp_ms.unwrap_or_default(),
            })
        })
        .collect()
}

/// The content of a missed call the phone kept in the history, which
/// carries no message, only its kind.
fn missed_call_stub(info: &wa::WebMessageInfo) -> Option<Content> {
    use wa::web_message_info::StubType;
    let kind = match info.message_stub_type? {
        StubType::CALL_MISSED_VOICE | StubType::CALL_MISSED_GROUP_VOICE => {
            ContentKind::MissedVoiceCall
        }
        StubType::CALL_MISSED_VIDEO | StubType::CALL_MISSED_GROUP_VIDEO => {
            ContentKind::MissedVideoCall
        }
        _ => return None,
    };
    Some(Content {
        kind,
        text: None,
        quote: None,
        media: None,
        extra: None,
        forwarding: None,
        link: None,
        secret: None,
        view_once: false,
    })
}

fn history_content(chat: &ChatId, info: &wa::WebMessageInfo) -> Option<MessageChange> {
    let key = info.key.as_option()?;
    let id = key.id.clone()?;
    let (content, pairing) = match info.message.as_option() {
        Some(message) => read(message, &id)?,
        None => (missed_call_stub(info)?, None),
    };
    let from_me = key.from_me.unwrap_or(false);
    let in_group = chat.is_group() && !from_me;
    let sender = info.participant.as_ref().or(key.participant.as_ref());
    Some(filed(
        pairing,
        Message {
            chat: chat.clone(),
            id,
            from_me,
            sender: sender.filter(|_| in_group).map(|jid| ChatId::new(jid)),
            author: info.push_name.clone().filter(|_| in_group),
            sent_at: info
                .message_timestamp
                .and_then(|s| i64::try_from(s).ok())
                .unwrap_or(0),
            kind: content.kind,
            text: content.text,
            quote: content.quote,
            media: content.media,
            extra: content.extra,
            forwarding: content.forwarding,
            link: content.link,
            // The history keeps it beside the message too.
            secret: content.secret.or_else(|| info.message_secret.clone()),
            view_once: view_once(content.view_once, from_me),
            media_file: None,
            media_poster: None,
            starred: false,
            sender_phone: None,
            edited: false,
            deleted: false,
            kept: crate::message::Kept::default(),
            delivery: if from_me {
                history_delivery(info)
            } else {
                Delivery::Sent
            },
        },
    ))
}

#[cfg(test)]
mod tests {
    use natizap_protocol::whatsapp_rust::prelude::{MessageBuilderExt as _, MessageField};
    use natizap_protocol::whatsapp_rust::types::events::{Receipt, ServerAck};
    use natizap_protocol::whatsapp_rust::types::message::MessageSource;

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
    fn files_the_history_in_the_order_it_was_sent() {
        let mut conversation = wa::Conversation::default();
        conversation.id = "5511900000000@s.whatsapp.net".into();
        // Newest first, in the same second, as the phone sends them.
        conversation.messages = ["second", "first"]
            .map(|id| {
                let mut key = wa::MessageKey::default();
                key.id = Some(id.into());
                let mut info = wa::WebMessageInfo::default();
                info.key = MessageField::some(key);
                info.message = MessageField::some(wa::Message::text(id));
                info.message_timestamp = Some(10);
                let mut entry = wa::HistorySyncMsg::default();
                entry.message = MessageField::some(info);
                entry
            })
            .into();
        let filed: Vec<String> = conversation_changes(&conversation)
            .into_iter()
            .filter_map(|change| match change {
                MessageChange::Received(message) => Some(message.id),
                _ => None,
            })
            .collect();
        assert_eq!(filed, ["first", "second"]);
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
