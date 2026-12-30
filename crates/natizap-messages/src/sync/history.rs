//! What the phone sends of the past: messages, their reactions and votes,
//! and the tags of a group's members.

use natizap_protocol::whatsapp_rust::prelude::wa;
use natizap_protocol::whatsapp_rust::types::events::LazyHistorySync;
use natizap_protocol::{ChatId, Content, ContentKind, Extra, MemberTag};

use super::{filed, read, view_once};
use crate::message::{Delivery, Message, MessageChange, Tagged};

fn history_delivery(info: &wa::WebMessageInfo) -> Delivery {
    use wa::web_message_info::Status;
    match info.status {
        Some(Status::DELIVERY_ACK) => Delivery::Delivered,
        Some(Status::READ | Status::PLAYED) => Delivery::Read,
        _ => Delivery::Sent,
    }
}

pub(super) fn history_changes(history: &LazyHistorySync) -> Vec<MessageChange> {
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
    let tags: Vec<Tagged> = conversation
        .participant
        .iter()
        .filter_map(|member| {
            Some(Tagged {
                person: vec![ChatId::new(&member.user_jid)],
                tag: MemberTag::of(member.member_label.as_option()?),
            })
        })
        .collect();
    let tagged = (!tags.is_empty()).then(|| MessageChange::Tagged {
        chat: chat.clone(),
        tags,
    });
    conversation
        .messages
        .iter()
        .rev()
        .filter_map(|entry| entry.message.as_option())
        .flat_map(|info| history_message(&chat, info))
        .chain(tagged)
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

    use super::*;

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
    fn learns_the_tags_members_had_before_this_device_was_linked() {
        let mut label = wa::MemberLabel::default();
        label.label = Some("Síndica".into());
        label.label_timestamp = Some(10);
        let mut tagged = wa::GroupParticipant::default();
        tagged.user_jid = "5@lid".into();
        tagged.member_label = MessageField::some(label);
        let mut conversation = wa::Conversation::default();
        conversation.id = "1@g.us".into();
        conversation.participant = vec![tagged, wa::GroupParticipant::default()];
        assert_eq!(
            conversation_changes(&conversation),
            [MessageChange::Tagged {
                chat: ChatId::new("1@g.us"),
                tags: vec![Tagged {
                    person: vec![ChatId::new("5@lid")],
                    tag: MemberTag {
                        text: "Síndica".into(),
                        set_at: 10,
                    },
                }],
            }]
        );
    }
}
