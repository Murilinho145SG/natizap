//! The messages a summary points to: those involving the user, and those
//! that stand out from the rest by simple signs anyone would notice.

use std::collections::{HashMap, HashSet};

use natizap_protocol::ContentKind;

use super::words::{as_written, words};
use super::{Chat, Why};
use crate::library::web_links;
use crate::message::Message;

/// The most messages involving the user listed; the latest are kept.
const MOST_INVOLVING: usize = 8;

/// The most messages that stand out listed.
const MOST_STANDOUTS: usize = 5;

/// How high a message must score to stand out at all.
const STANDOUT_SCORE: f32 = 1.5;

/// Messages sharing more of their words than this with one already picked
/// say the same thing again.
const SAME_THING: f32 = 0.5;

/// The most topics named.
const MOST_TOPICS: usize = 5;

/// The messages among `missed` that involve the user, oldest first, and
/// how: mentioning them, answering one of their messages, or, in a
/// one-to-one chat, asking them something.
pub(super) fn involving<'a>(chat: &Chat<'a>, missed: &[&'a Message]) -> Vec<(&'a Message, Why)> {
    let own_digits: Vec<&str> = chat
        .own
        .iter()
        .filter_map(|own| own.as_str().split_once('@').map(|(user, _)| user))
        .collect();
    let own_messages: HashSet<&str> = chat
        .messages
        .iter()
        .filter(|message| message.from_me)
        .map(|message| message.id.as_str())
        .collect();
    let mut found: Vec<(&'a Message, Why)> = missed
        .iter()
        .filter_map(|&message| {
            let text = message.text.as_deref().unwrap_or_default();
            let mentions = own_digits
                .iter()
                .any(|digits| text.contains(&format!("@{digits}")));
            let answers = message.quote.as_ref().is_some_and(|quote| {
                own_messages.contains(quote.id.as_str())
                    || quote
                        .sender
                        .as_ref()
                        .is_some_and(|sender| chat.own.contains(sender))
            });
            let why = if mentions {
                Why::Mention
            } else if answers {
                Why::Reply
            } else if chat.one_to_one && text.contains('?') {
                Why::Question
            } else {
                return None;
            };
            Some((message, why))
        })
        .collect();
    let extra = found.len().saturating_sub(MOST_INVOLVING);
    found.drain(..extra);
    found
}

/// The messages among `missed` that stand out, oldest first, leaving out
/// those already listed as `involving` the user; and the words most of
/// the missed messages used, the most used first.
pub(super) fn standouts<'a>(
    chat: &Chat<'a>,
    missed: &[&'a Message],
    involving: &[(&'a Message, Why)],
) -> (Vec<&'a Message>, Vec<String>) {
    let said: Vec<HashSet<String>> = missed
        .iter()
        .map(|message| words(message.text.as_deref().unwrap_or_default()))
        .collect();
    let mut spread: HashMap<&str, usize> = HashMap::new();
    for word in said.iter().flatten() {
        *spread.entry(word.as_str()).or_default() += 1;
    }
    let mut answered: HashMap<&str, usize> = HashMap::new();
    for message in missed {
        if let Some(quote) = &message.quote {
            *answered.entry(quote.id.as_str()).or_default() += 1;
        }
    }
    let listed: HashSet<&str> = involving
        .iter()
        .map(|(message, _)| message.id.as_str())
        .collect();

    let mut scored: Vec<(f32, usize)> = missed
        .iter()
        .enumerate()
        .filter(|(_, message)| !listed.contains(message.id.as_str()))
        .filter_map(|(index, message)| {
            let signs = Signs {
                words: &said[index],
                spread: &spread,
                reactions: chat.reactions.get(&message.id).copied().unwrap_or(0),
                answers: answered.get(message.id.as_str()).copied().unwrap_or(0),
                by_admin: [message.sender.as_ref(), message.sender_phone.as_ref()]
                    .into_iter()
                    .flatten()
                    .any(|sender| chat.admins.contains(sender)),
            };
            let score = signs.score(message)?;
            (score >= STANDOUT_SCORE).then_some((score, index))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));

    let mut picked: Vec<usize> = Vec::new();
    for (_, index) in scored {
        if picked.len() == MOST_STANDOUTS {
            break;
        }
        let repeats = picked
            .iter()
            .any(|&kept| overlap(&said[kept], &said[index]) > SAME_THING);
        if !repeats {
            picked.push(index);
        }
    }
    picked.sort_unstable();

    let mut topics: Vec<(&str, usize)> = spread
        .into_iter()
        .filter(|(_, count)| *count >= 2)
        .collect();
    topics.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let topics = topics
        .into_iter()
        .take(MOST_TOPICS)
        .map(|(word, _)| {
            as_written(
                word,
                missed.iter().filter_map(|message| message.text.as_deref()),
            )
        })
        .collect();

    (
        picked.into_iter().map(|index| missed[index]).collect(),
        topics,
    )
}

/// What makes a message stand out, besides its own text.
struct Signs<'a> {
    /// The words it is about.
    words: &'a HashSet<String>,
    /// In how many of the missed messages each word is.
    spread: &'a HashMap<&'a str, usize>,
    /// How many people reacted to it.
    reactions: usize,
    /// How many of the missed messages answer it.
    answers: usize,
    /// Written by someone who runs the group.
    by_admin: bool,
}

impl Signs<'_> {
    /// How much `message` stands out; `None` for a message with too little
    /// in it to stand out at all, such as "ok" or a laugh nobody answered.
    #[expect(
        clippy::cast_precision_loss,
        reason = "counts of messages and letters, far below where f32 loses whole numbers"
    )]
    fn score(&self, message: &Message) -> Option<f32> {
        let text = message.text.as_deref().unwrap_or_default();
        let link = message.link.is_some() || !web_links(text).is_empty();
        let attached = matches!(
            message.kind,
            ContentKind::Photo | ContentKind::Video | ContentKind::Document
        );
        if self.words.len() < 2 && !link && !attached && self.reactions == 0 && self.answers == 0 {
            return None;
        }
        // Words many messages share are what the talk was about.
        let topic: f32 = self
            .words
            .iter()
            .filter_map(|word| self.spread.get(word.as_str()))
            .filter(|&&count| count >= 2)
            .map(|&count| (count as f32).ln())
            .sum::<f32>()
            .min(4.0);
        let mut score = topic
            + (text.chars().count() as f32 / 100.0).min(1.5)
            + 1.5 * (1.0 + self.reactions as f32).ln()
            + self.answers.min(3) as f32;
        if text.contains('?') {
            score += 1.0;
        }
        if link {
            score += 1.0;
        }
        if attached && !text.is_empty() {
            score += 0.5;
        }
        if self.by_admin {
            score += 1.5;
        }
        Some(score)
    }
}

/// How much of their words `a` and `b` share, from 0 to 1.
#[expect(
    clippy::cast_precision_loss,
    reason = "counts of words, far below where f32 loses whole numbers"
)]
fn overlap(a: &HashSet<String>, b: &HashSet<String>) -> f32 {
    let union = a.union(b).count();
    if union == 0 {
        return 0.0;
    }
    a.intersection(b).count() as f32 / union as f32
}
