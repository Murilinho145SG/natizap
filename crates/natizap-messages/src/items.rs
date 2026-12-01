use chrono::{DateTime, Datelike as _, Local, NaiveDate, TimeZone as _};
use gpui::{Image, SharedString};
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use natizap_protocol::{
    CallDetails, CallOutcome, ChatId, ContentKind, Extra, Forward, Forwarding, Mark, Marked, Reply,
};

pub(crate) use crate::authors::Members;
use crate::authors::Tint;
use crate::authors::{Author, Mentioned, Senders};
use crate::log::Forwarded;
use crate::media::Fetch;
use crate::message::{Delivery, Message, Reaction};
use crate::poll::{Addons, PollState};
use crate::preview::preview;

/// Messages from the same side closer than this read as one burst.
const BURST_GAP_SECONDS: i64 = 5 * 60;

/// One row of a conversation.
#[derive(Debug, Clone)]
pub(crate) enum Item {
    /// Separates days: "Today", "Yesterday", a weekday or a date.
    Day(SharedString),
    /// A message.
    Bubble(Box<Bubble>),
}

/// A message, ready to render.
#[derive(Debug, Clone)]
pub(crate) struct Bubble {
    pub(crate) id: SharedString,
    pub(crate) from_me: bool,
    /// Sender name and its color; only on the first bubble of a burst in a
    /// group.
    pub(crate) author: Option<Author>,
    /// Forwarded, and how often.
    pub(crate) forwarding: Option<Forwarding>,
    pub(crate) body: Body,
    /// The attachment, shown above the text.
    pub(crate) media: Option<MediaView>,
    /// The photos and videos sent right after `media`, when it heads an
    /// album: they show with it as one grid.
    pub(crate) album: Vec<MediaView>,
    /// The message it replies to.
    pub(crate) quote: Option<QuotePreview>,
    /// What to quote when replying to it.
    pub(crate) reply: Reply,
    /// Reactions, most common first.
    pub(crate) reactions: Vec<ReactionChip>,
    /// The emoji this account reacted with, if any.
    pub(crate) my_reaction: Option<String>,
    /// Who wrote it and their color, in groups; shown when replying.
    pub(crate) sender: Option<Author>,
    pub(crate) time: SharedString,
    /// When it was sent, in seconds since the Unix epoch.
    pub(crate) sent_at: i64,
    pub(crate) delivery: Delivery,
    /// Starred by this account.
    pub(crate) starred: bool,
    /// Who wrote it, as message keys name them: only in groups, and only
    /// for others' messages.
    pub(crate) participant: Option<ChatId>,
    /// The text as written, markup included, for forwarding.
    pub(crate) source_text: Option<String>,
    /// Starts a new burst, so it gets more space above it.
    pub(crate) starts_burst: bool,
    /// The votes, on a poll.
    pub(crate) poll: Option<PollState>,
}

/// What a bubble shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Body {
    /// The message was deleted for everyone.
    Deleted,
    /// A call, made or that rang, and how it went.
    Call {
        /// It was a video call.
        video: bool,
        details: CallDetails,
    },
    /// The message's content.
    Content {
        /// What the media is, for non-text messages.
        media: Option<&'static str>,
        /// Text or caption, with its markup applied.
        text: Option<Text>,
        /// Shared contacts or a poll.
        extra: Option<Extra>,
        /// Changed after sending.
        edited: bool,
    },
}

/// An attachment, ready to render: a preview at display size and what to
/// fetch or open on click.
#[derive(Debug, Clone)]
pub(crate) struct MediaView {
    pub(crate) fetch: Fetch,
    /// The downloaded file, once there is one.
    pub(crate) file: Option<PathBuf>,
    /// A still of a downloaded video.
    pub(crate) poster: Option<PathBuf>,
    /// The inline preview, shown until the file is downloaded.
    pub(crate) preview: Option<Arc<Image>>,
    /// Display size in pixels, for photos, videos and stickers.
    pub(crate) size: (f32, f32),
    /// A document's name.
    pub(crate) name: Option<SharedString>,
    /// Duration, or a document's pages, type and size.
    pub(crate) detail: Option<SharedString>,
}

/// One emoji under a bubble and how many people reacted with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReactionChip {
    pub(crate) emoji: SharedString,
    pub(crate) count: usize,
}

/// The quoted message shown at the top of a reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct QuotePreview {
    /// The quoted message's id, to go to it.
    pub(crate) id: SharedString,
    pub(crate) author: SharedString,
    /// The author's number beside a chosen name, in groups.
    pub(crate) phone: Option<SharedString>,
    pub(crate) color: Tint,
    pub(crate) text: SharedString,
    /// What the quoted message carries, for its icon.
    pub(crate) kind: ContentKind,
    /// The quoted photo's or video's preview, shown beside the text.
    pub(crate) thumbnail: Option<Arc<Image>>,
}

/// Message text with its markup read: what to show and how to style it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_field_names,
    reason = "`text` is the string shown; the other fields describe stretches of it"
)]
pub(crate) struct Text {
    pub(crate) text: SharedString,
    pub(crate) marks: Arc<[(Range<usize>, Mark)]>,
    /// Whom each mention in `text` names.
    pub(crate) mentions: Arc<[(Range<usize>, Mentioned)]>,
}

impl Bubble {
    /// What forwarding it sends again.
    pub(crate) fn forwarded(&self) -> Forwarded {
        Forwarded {
            forward: Forward {
                kind: self
                    .media
                    .as_ref()
                    .map_or(ContentKind::Text, |media| media.fetch.kind),
                text: self.source_text.clone(),
                media: self.media.as_ref().map(|media| media.fetch.media.clone()),
            },
            file: self.media.as_ref().and_then(|media| media.file.clone()),
        }
    }

    /// Whether message `id` shows in this bubble: it is the bubble's own,
    /// or a picture folded into its album.
    pub(crate) fn holds(&self, id: &str) -> bool {
        self.id.as_ref() == id || self.album.iter().any(|media| media.fetch.message_id == id)
    }
}

impl Text {
    /// `source`'s markup read, its mentions naming whom `senders` knows.
    fn parse(source: &str, senders: &Senders<'_>) -> Self {
        let mut marked = Marked::parse(source);
        let mentions = marked
            .name_mentions(|digits| senders.mentioned(digits).name)
            .into_iter()
            .map(|(range, digits)| (range, senders.mentioned(&digits)))
            .collect();
        Self {
            text: marked.text.into(),
            marks: marked.marks.into(),
            mentions,
        }
    }
}

/// Lays out `messages` (oldest first) as rows, with day separators.
/// `contact` names the other side of a one-to-one chat, whose messages
/// carry no sender of their own.
pub(crate) fn items(
    messages: &[Message],
    addons: &Addons<'_>,
    contact: &str,
    members: &Members,
    now: DateTime<Local>,
) -> Vec<Item> {
    let senders = Senders::of(messages, members);
    let by_id: HashMap<&str, &Message> = messages
        .iter()
        .map(|message| (message.id.as_str(), message))
        .collect();
    let mut items = Vec::with_capacity(messages.len() + 8);
    let mut previous: Option<(&Message, NaiveDate)> = None;
    let mut folded = vec![false; messages.len()];
    for run in album::albums(messages) {
        folded[run.start + 1..run.end].fill(true);
    }
    for (message, folded) in messages.iter().zip(folded) {
        let Some(sent) = Local.timestamp_opt(message.sent_at, 0).single() else {
            continue;
        };
        let day = sent.date_naive();
        if folded && let Some(Item::Bubble(album)) = items.last_mut() {
            album::fold(album, message, sent, &senders);
            previous = Some((message, day));
            continue;
        }
        let new_day = previous.is_none_or(|(_, previous_day)| previous_day != day);
        if new_day {
            items.push(Item::Day(day_label(day, now).into()));
        }
        let starts_burst = new_day
            || previous.is_none_or(|(previous, _)| {
                previous.from_me != message.from_me
                    || previous.sender != message.sender
                    || message.sent_at - previous.sent_at > BURST_GAP_SECONDS
            });
        let mut bubble = bubble(message, sent, starts_burst, &by_id, contact, &senders);
        bubble.poll = PollState::of(
            message,
            addons.votes.get(&message.id).map_or(&[], Vec::as_slice),
            |voter| senders.name_of(voter),
        );
        if let Some(reactions) = addons.reactions.get(&message.id) {
            bubble.my_reaction = reactions
                .iter()
                .find(|reaction| reaction.mine)
                .map(|r| r.emoji.clone());
            bubble.reactions = chips(reactions);
        }
        items.push(Item::Bubble(Box::new(bubble)));
        previous = Some((message, day));
    }
    items
}

fn bubble(
    message: &Message,
    sent: DateTime<Local>,
    starts_burst: bool,
    by_id: &HashMap<&str, &Message>,
    contact: &str,
    senders: &Senders<'_>,
) -> Bubble {
    let sender = message
        .sender
        .as_ref()
        .map(|sender| Author::of(message, sender, senders));
    let author = sender.clone().filter(|_| starts_burst);
    let quote = quote_preview(message, by_id, contact, senders);
    Bubble {
        id: message.id.clone().into(),
        from_me: message.from_me,
        author,
        forwarding: message.forwarding,
        body: if message.deleted {
            Body::Deleted
        } else if let Some((video, details)) = call_of(message) {
            Body::Call { video, details }
        } else {
            Body::Content {
                // Downloadable attachments render themselves; the rest
                // (locations, contacts, polls) are named.
                media: (message.kind != ContentKind::Text
                    && message.media.is_none()
                    && message.extra.is_none())
                .then(|| message.kind.label()),
                text: message
                    .text
                    .as_deref()
                    .map(|text| Text::parse(text, senders)),
                extra: message.extra.clone(),
                edited: message.edited,
            }
        },
        media: media_view(message),
        album: Vec::new(),
        quote,
        reactions: Vec::new(),
        my_reaction: None,
        poll: None,
        sender,
        reply: Reply {
            from_status: false,
            id: message.id.clone(),
            // In 1:1 chats only the other person can be the sender.
            sender: (!message.from_me).then(|| {
                message
                    .sender
                    .clone()
                    .unwrap_or_else(|| message.chat.clone())
            }),
            text: summary(message),
        },
        time: sent.format("%H:%M").to_string().into(),
        sent_at: message.sent_at,
        delivery: message.delivery,
        starred: message.starred,
        participant: message.sender.clone().filter(|_| !message.from_me),
        source_text: message.text.clone(),
        starts_burst,
    }
}

/// Largest box a photo or video preview may take.
const MEDIA_BOX: (f32, f32) = (300.0, 340.0);
/// Stickers render at a fixed size, like on the phone.
const STICKER_SIZE: f32 = 150.0;

/// The block at the top of a reply: the quoted message as loaded, else
/// what the reply carried of it.
fn quote_preview(
    message: &Message,
    by_id: &HashMap<&str, &Message>,
    contact: &str,
    senders: &Senders<'_>,
) -> Option<QuotePreview> {
    message
        .quote
        .as_ref()
        .map(|quote| match by_id.get(quote.id.as_str()) {
            Some(quoted) => {
                let (author, color, phone) = match (&quoted.sender, quoted.from_me) {
                    (_, true) => ("You".into(), Tint::Accent, None),
                    (Some(sender), false) => {
                        let author = Author::of(quoted, sender, senders);
                        (author.name, author.color, author.phone)
                    }
                    (None, false) => (
                        contact.to_owned().into(),
                        Tint::person(quoted.chat.as_str()),
                        None,
                    ),
                };
                QuotePreview {
                    id: quote.id.clone().into(),
                    author,
                    phone,
                    color,
                    text: quote_text(quoted).into(),
                    kind: quoted.kind,
                    thumbnail: quoted
                        .media
                        .as_ref()
                        .and_then(|media| media.thumbnail.clone())
                        .filter(|_| {
                            matches!(
                                quoted.kind,
                                ContentKind::Photo | ContentKind::Video | ContentKind::Sticker
                            )
                        })
                        .map(|bytes| preview(quoted.kind, bytes)),
                }
            }
            // The quoted message is older than what is loaded, or was never
            // synced: fall back to what the reply carried.
            None => QuotePreview {
                id: quote.id.clone().into(),
                author: quote
                    .sender
                    .as_ref()
                    .and_then(ChatId::phone_number)
                    .unwrap_or_else(|| "Message".to_owned())
                    .into(),
                phone: None,
                color: Tint::Muted,
                text: quote
                    .summary
                    .as_deref()
                    .map_or_default(|text| Marked::parse(text).text)
                    .into(),
                kind: ContentKind::Text,
                thumbnail: None,
            },
        })
}

#[expect(
    clippy::cast_precision_loss,
    reason = "image sides are far below f32's exact range"
)]
pub(crate) fn media_view(message: &Message) -> Option<MediaView> {
    let fetch = Fetch::of(message)?;
    let media = &fetch.media;
    let size = match (message.kind, media.width, media.height) {
        (ContentKind::Sticker, ..) => (STICKER_SIZE, STICKER_SIZE),
        (_, Some(width), Some(height)) if width > 0 && height > 0 => {
            let (width, height) = (width as f32, height as f32);
            let scale = (MEDIA_BOX.0 / width).min(MEDIA_BOX.1 / height).min(1.0);
            ((width * scale).max(120.0), (height * scale).max(80.0))
        }
        _ => (260.0, 200.0),
    };
    let detail = match message.kind {
        ContentKind::Video | ContentKind::VoiceMessage | ContentKind::Audio => media
            .seconds
            .map(|seconds| format!("{}:{:02}", seconds / 60, seconds % 60)),
        ContentKind::Document => Some(
            [
                // Files that are not paged documents come with 0 pages.
                media
                    .pages
                    .filter(|pages| *pages > 0)
                    .map(|pages| match pages {
                        1 => "1 page".to_owned(),
                        pages => format!("{pages} pages"),
                    }),
                media
                    .file_name
                    .as_deref()
                    .and_then(|name| name.rsplit_once('.'))
                    .map(|(_, extension)| extension.to_uppercase()),
                media.size.map(file_size),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · "),
        ),
        _ => None,
    };
    let file = message.media_file.clone();
    let poster = message
        .media_poster
        .clone()
        .filter(|poster| poster.exists());
    // Softening costs a decode and an encode; skip it when the file or a
    // still shows instead.
    let shown_instead = poster.is_some()
        || matches!(message.kind, ContentKind::Photo | ContentKind::Sticker)
            && file.as_deref().is_some_and(Path::exists);
    let preview = media
        .thumbnail
        .clone()
        .filter(|_| !shown_instead)
        .map(|bytes| preview(message.kind, bytes));
    Some(MediaView {
        file,
        poster,
        preview,
        size,
        name: media.file_name.clone().map(Into::into),
        detail: detail.map(Into::into),
        fetch,
    })
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a rounded size needs no exact bytes"
)]
pub(crate) fn file_size(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} B"),
        1_000..1_000_000 => format!("{:.0} kB", bytes as f64 / 1e3),
        1_000_000..1_000_000_000 => format!("{:.1} MB", bytes as f64 / 1e6),
        _ => format!("{:.1} GB", bytes as f64 / 1e9),
    }
}

fn chips(reactions: &[Reaction]) -> Vec<ReactionChip> {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for reaction in reactions {
        match counts
            .iter_mut()
            .find(|(emoji, _)| *emoji == reaction.emoji)
        {
            Some((_, count)) => *count += 1,
            None => counts.push((&reaction.emoji, 1)),
        }
    }
    counts.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
    counts
        .into_iter()
        .map(|(emoji, count)| ReactionChip {
            emoji: emoji.to_owned().into(),
            count,
        })
        .collect()
}

/// The quoted message's line: its caption or text, a voice note's length,
/// or else what it is. The icon beside it already says it is a photo, so a
/// caption stands alone.
fn quote_text(message: &Message) -> String {
    let caption = message.text.as_deref().map(|text| Marked::parse(text).text);
    let length = message
        .media
        .as_ref()
        .and_then(|media| media.seconds)
        .map(|seconds| format!("{}:{:02}", seconds / 60, seconds % 60));
    match (caption, message.kind) {
        (Some(text), _) => text,
        (None, ContentKind::VoiceMessage | ContentKind::Audio) => {
            length.unwrap_or_else(|| message.kind.label().to_owned())
        }
        (None, kind) => kind.label().to_owned(),
    }
}

/// One plain line describing a message.
pub(crate) fn summary(message: &Message) -> String {
    let text = message.text.as_deref().map(|text| Marked::parse(text).text);
    match (text, message.kind) {
        (Some(text), ContentKind::Text) => text,
        (Some(caption), kind) => format!("{}: {caption}", kind.label()),
        (None, kind) => kind.label().to_owned(),
    }
}

fn day_label(day: NaiveDate, now: DateTime<Local>) -> String {
    match (now.date_naive() - day).num_days() {
        ..=0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        2..=6 => day.format("%A").to_string(),
        _ if day.year() == now.year() => day.format("%-d %B").to_string(),
        _ => day.format("%-d %B %Y").to_string(),
    }
}

mod album;

/// Whether `message` is a call, and how it went: the missed calls the
/// phone's history marks carry no more than that they were missed.
fn call_of(message: &Message) -> Option<(bool, CallDetails)> {
    let missed = CallDetails {
        incoming: true,
        outcome: CallOutcome::Missed,
        seconds: None,
    };
    match (message.kind, &message.extra) {
        (ContentKind::VoiceCall | ContentKind::VideoCall, Some(Extra::Call(details))) => {
            Some((message.kind == ContentKind::VideoCall, *details))
        }
        (ContentKind::MissedVoiceCall | ContentKind::VoiceCall, _) => Some((false, missed)),
        (ContentKind::MissedVideoCall | ContentKind::VideoCall, _) => Some((true, missed)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
