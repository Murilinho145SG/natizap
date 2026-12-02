//! What the user missed in a chat, summed up on this computer by rules,
//! with no language model: who wrote and how much, what involves the
//! user, the messages that stand out, and what was shared.

use std::collections::HashMap;

use natizap_protocol::{ChatId, ContentKind};

use crate::library::web_links;
use crate::message::Message;

mod picks;
mod words;

/// Messages summed up when the user has none unread and wrote none of
/// the latest: the recent talk.
const RECENT: usize = 100;

/// The most messages summed up at once.
const MOST: usize = 500;

/// A message the summary points to, to go to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pick {
    /// WhatsApp's id of the message.
    pub(crate) id: String,
    /// When it was sent, in Unix seconds.
    pub(crate) sent_at: i64,
    /// Who wrote it.
    pub(crate) who: String,
    /// Its text or caption, if any.
    pub(crate) text: Option<String>,
    /// What it carries, said when it has no text.
    pub(crate) kind: ContentKind,
    /// Why it is picked.
    pub(crate) why: Why,
}

/// Why a message is picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Why {
    /// It mentions the user.
    Mention,
    /// It answers one of the user's messages.
    Reply,
    /// It asks the user something, in a one-to-one chat.
    Question,
    /// It stands out among the rest.
    Standout,
}

/// Something shared while the user was away: how many, and the first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shared {
    /// How many were shared.
    pub(crate) count: usize,
    /// The first of them, to go to.
    pub(crate) first: Pick,
}

/// What the user missed in a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Digest {
    /// How many messages others sent.
    pub(crate) messages: usize,
    /// When the first and the last of them were sent, in Unix seconds.
    pub(crate) span: (i64, i64),
    /// Who wrote, the most active first, with how many messages each.
    pub(crate) people: Vec<(String, usize)>,
    /// The words most of them used, the most used first.
    pub(crate) topics: Vec<String>,
    /// What involves the user: mentions, answers and questions, oldest
    /// first.
    pub(crate) involving: Vec<Pick>,
    /// The messages that stand out, oldest first.
    pub(crate) standouts: Vec<Pick>,
    /// Links shared.
    pub(crate) links: Option<Shared>,
    /// Photos and videos shared.
    pub(crate) media: Option<Shared>,
    /// Documents shared.
    pub(crate) documents: Option<Shared>,
}

/// A chat's latest messages, to sum up what the user missed in them.
pub(crate) struct Chat<'a> {
    /// The messages, oldest first: those missed and some before them.
    pub(crate) messages: &'a [Message],
    /// How many messages others sent are unread; 0 when none are.
    pub(crate) unread: usize,
    /// How many people reacted to each message, by id.
    pub(crate) reactions: &'a HashMap<String, usize>,
    /// Every address of this account.
    pub(crate) own: &'a [ChatId],
    /// Who runs the chat, when it is a group: what they say counts more.
    pub(crate) admins: &'a [ChatId],
    /// Whether it is a one-to-one chat, where a question is to the user.
    pub(crate) one_to_one: bool,
    /// Who wrote a message.
    pub(crate) name_of: &'a dyn Fn(&Message) -> String,
}

/// What the user missed in `chat`: its unread messages, else what others
/// wrote after the user last did, else the recent talk. `None` when there
/// is nothing to sum up.
pub(crate) fn digest(chat: &Chat<'_>) -> Option<Digest> {
    let start = missed_from(chat.messages, chat.unread);
    let missed: Vec<&Message> = chat.messages[start..]
        .iter()
        .filter(|message| !message.from_me && !message.deleted && !is_call(message.kind))
        .collect();
    let (first, last) = (missed.first()?, missed.last()?);
    let mut people: Vec<(String, usize)> = Vec::new();
    for message in &missed {
        let who = (chat.name_of)(message);
        match people.iter_mut().find(|(name, _)| *name == who) {
            Some((_, count)) => *count += 1,
            None => people.push((who, 1)),
        }
    }
    people.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let pick = |message: &Message, why: Why| Pick {
        id: message.id.clone(),
        sent_at: message.sent_at,
        who: (chat.name_of)(message),
        text: message.text.clone().filter(|text| !text.trim().is_empty()),
        kind: message.kind,
        why,
    };
    let shared = |keeps: &dyn Fn(&Message) -> bool| {
        let mut kept = missed.iter().filter(|message| keeps(message));
        let first = kept.next()?;
        Some(Shared {
            count: 1 + kept.count(),
            first: pick(first, Why::Standout),
        })
    };
    let involving = picks::involving(chat, &missed);
    let (standouts, topics) = picks::standouts(chat, &missed, &involving);
    Some(Digest {
        messages: missed.len(),
        span: (first.sent_at, last.sent_at),
        people,
        topics,
        involving: involving
            .iter()
            .map(|(message, why)| pick(message, *why))
            .collect(),
        standouts: standouts
            .into_iter()
            .map(|message| pick(message, Why::Standout))
            .collect(),
        links: shared(&|message| {
            message.link.is_some()
                || message
                    .text
                    .as_deref()
                    .is_some_and(|text| !web_links(text).is_empty())
        }),
        media: shared(&|message| matches!(message.kind, ContentKind::Photo | ContentKind::Video)),
        documents: shared(&|message| message.kind == ContentKind::Document),
    })
}

/// Where what the user missed starts among `messages`, oldest first: the
/// first of the `unread` last ones others sent, else the first after the
/// user last wrote, else the start of the recent talk.
fn missed_from(messages: &[Message], unread: usize) -> usize {
    let start = if unread > 0 {
        messages
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, message)| !message.from_me)
            .nth(unread - 1)
            .map_or(0, |(index, _)| index)
    } else {
        match messages.iter().rposition(|message| message.from_me) {
            Some(own) if own + 1 < messages.len() => own + 1,
            _ => messages.len().saturating_sub(RECENT),
        }
    };
    start.max(messages.len().saturating_sub(MOST))
}

/// How many of a chat's latest messages to read to sum up `unread` ones:
/// those, and the talk before them that replies may quote.
pub(crate) fn reading(unread: usize) -> usize {
    unread.clamp(RECENT, MOST) + RECENT
}

fn is_call(kind: ContentKind) -> bool {
    matches!(
        kind,
        ContentKind::VoiceCall
            | ContentKind::VideoCall
            | ContentKind::MissedVoiceCall
            | ContentKind::MissedVideoCall
    )
}

#[cfg(test)]
mod tests;
