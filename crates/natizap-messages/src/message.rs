use std::path::PathBuf;

use natizap_protocol::{
    ChatId, ContentKind, Extra, Forwarding, LinkPreview, Media, MemberTag, Quote, SealedVote,
};

/// How far a message this account sent has gone. Received messages are
/// always [`Delivery::Sent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Delivery {
    /// WhatsApp did not accept it.
    Failed,
    /// Handed to WhatsApp from this computer, not yet accepted.
    Sending,
    /// Accepted by WhatsApp.
    Sent,
    /// Reached the recipient's phone.
    Delivered,
    /// Read (or played) by the recipient.
    Read,
}

impl Delivery {
    /// Every state, in order.
    pub(crate) const ALL: [Self; 5] = [
        Self::Failed,
        Self::Sending,
        Self::Sent,
        Self::Delivered,
        Self::Read,
    ];

    /// Stable name for storage.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Failed => "failed",
            Self::Sending => "sending",
            Self::Sent => "sent",
            Self::Delivered => "delivered",
            Self::Read => "read",
        }
    }

    /// The state stored as `name`.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|delivery| delivery.name() == name)
    }
}

/// Where a photo, video or voice message that opens only once stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViewOnce {
    /// Received and not opened yet: a click opens it, once.
    Sealed,
    /// Received and opened: its file is gone.
    Opened,
    /// Received, but WhatsApp keeps it for the phone: linked devices are
    /// never sent what opens only once.
    OnPhone,
    /// Sent by this account; it never opens here, as on the phone.
    Sent,
}

impl ViewOnce {
    /// Every state.
    const ALL: [Self; 4] = [Self::Sealed, Self::Opened, Self::OnPhone, Self::Sent];

    /// Stable number for storage.
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Sealed => 1,
            Self::Opened => 2,
            Self::OnPhone => 3,
            Self::Sent => 4,
        }
    }

    /// The state stored as `code`.
    pub(crate) fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.code() == code)
    }
}

/// Someone in a group and the tag they set for themselves there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tagged {
    /// Every address they are known under.
    pub(crate) person: Vec<ChatId>,
    pub(crate) tag: MemberTag,
}

/// What the user asked to keep of a message after its sender changed it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Kept {
    /// It was deleted for everyone and is still readable here, unlike a
    /// [`Message::deleted`] one.
    pub(crate) revoked: bool,
    /// What it said before its edits is here too.
    pub(crate) versions: bool,
}

/// One message in a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "sent from here, edited, deleted and starred are independent facts \
              WhatsApp keeps per message"
)]
pub(crate) struct Message {
    /// The chat address it was filed under.
    pub(crate) chat: ChatId,
    /// WhatsApp's id, or a local one while sending.
    pub(crate) id: String,
    /// Whether this account sent it.
    pub(crate) from_me: bool,
    /// Who sent it, in groups.
    pub(crate) sender: Option<ChatId>,
    /// The sender's self-chosen name, in groups.
    pub(crate) author: Option<String>,
    /// When it was sent, in Unix seconds.
    pub(crate) sent_at: i64,
    /// What it carries.
    pub(crate) kind: ContentKind,
    /// Text or caption.
    pub(crate) text: Option<String>,
    /// Changed after sending.
    pub(crate) edited: bool,
    /// Deleted for everyone.
    pub(crate) deleted: bool,
    /// What stayed readable of it, as the user asked.
    pub(crate) kept: Kept,
    /// Delivery state of messages sent from here.
    pub(crate) delivery: Delivery,
    /// The message this one replies to.
    pub(crate) quote: Option<Quote>,
    /// The attachment, if any.
    pub(crate) media: Option<Media>,
    /// Where the attachment was saved once downloaded.
    pub(crate) media_file: Option<PathBuf>,
    /// A still taken from a downloaded video, shown until it plays.
    pub(crate) media_poster: Option<PathBuf>,
    /// Starred by this account.
    pub(crate) starred: bool,
    /// The sender's phone-number address, in groups where `sender` is a
    /// privacy-preserving LID that shows no number.
    pub(crate) sender_phone: Option<ChatId>,
    /// Shared contacts, or a poll.
    pub(crate) extra: Option<Extra>,
    /// Forwarded, and how often.
    pub(crate) forwarding: Option<Forwarding>,
    /// The preview of a link in the text, as the sender's phone made it.
    pub(crate) link: Option<LinkPreview>,
    /// The secret votes on a poll are sealed with.
    pub(crate) secret: Option<Vec<u8>>,
    /// The photo, video or voice message opens only once, and where it
    /// stands.
    pub(crate) view_once: Option<ViewOnce>,
}

/// When a message was pinned, and until when it stays so, in Unix seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PinSpan {
    pub(crate) at: i64,
    pub(crate) until: i64,
}

/// One fact learned about the messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MessageChange {
    /// A message arrived, was sent elsewhere, or came with a history sync.
    Received(Message),
    /// Another copy of the photo or video message `original` brought:
    /// `better`, it takes that one's place. `copy` is what it shows as when
    /// the first is not here.
    Copied {
        original: String,
        better: bool,
        copy: Message,
    },
    /// A message's text was edited.
    Edited {
        chat: ChatId,
        id: String,
        text: Option<String>,
        /// When, in Unix seconds.
        at: i64,
    },
    /// Members of a group set or cleared their tags.
    Tagged { chat: ChatId, tags: Vec<Tagged> },
    /// A message was deleted for everyone.
    Deleted { chat: ChatId, id: String },
    /// A message was deleted from this account's devices only.
    Removed { chat: ChatId, id: String },
    /// This computer started sending a message under a local id.
    Sending(Message),
    /// WhatsApp accepted a message and gave it its real id; for a file,
    /// also where it now lives on WhatsApp's servers.
    Accepted {
        chat: ChatId,
        local_id: String,
        id: String,
        media: Option<Media>,
        /// Where a sticker's sound now lives, when it went with one.
        sound: Option<Media>,
        /// A poll's secret, chosen as it was sent.
        secret: Option<Vec<u8>>,
    },
    /// WhatsApp did not accept a message.
    Rejected { chat: ChatId, local_id: String },
    /// WhatsApp's own time, in Unix seconds, for a message this account
    /// sent: this computer's clock may be off, and the rest of the chat goes
    /// by WhatsApp's. Matched by the id WhatsApp gave it.
    Stamped { id: String, at: i64 },
    /// Messages this account sent got further. Receipts can name the chat by
    /// a different address than the message was filed under, so they match
    /// by id alone; ids are unique.
    Progressed {
        ids: Vec<String>,
        delivery: Delivery,
        /// Whose phone said so.
        by: ChatId,
        /// When, in Unix seconds.
        at: i64,
    },
    /// A message's attachment was downloaded to `file`, from `direct_path`
    /// when its sender's phone had to upload it again. Matched by id, and
    /// by which copy of the file it is ([`Media::copy_id`]): a better one
    /// may have come while the first downloaded.
    MediaSaved {
        message_id: String,
        copy_id: Option<String>,
        file: PathBuf,
        direct_path: Option<String>,
    },
    /// A still of a message's video was saved to `file`. Matched by id.
    PosterSaved { message_id: String, file: PathBuf },
    /// Someone pinned a message for everyone, or unpinned it (`None`).
    /// Matched by id.
    Pinned {
        message_id: String,
        pin: Option<PinSpan>,
    },
    /// This account starred or unstarred a message, here or on another
    /// device. Matched by id.
    Starred { message_id: String, starred: bool },
    /// Someone reacted to a message, or took their reaction back (`None`).
    /// `reactor` is `None` for this account. Matched by message id alone.
    Reacted {
        chat: ChatId,
        message_id: String,
        reactor: Option<ChatId>,
        emoji: Option<String>,
    },
    /// Someone voted on a poll, replacing their earlier vote; no options
    /// take it back. `voter` is `None` for this account. Matched by poll id
    /// alone; a vote older than the one kept is ignored.
    Voted {
        poll_id: String,
        voter: Option<ChatId>,
        options: Vec<String>,
        /// When it was cast, in Unix milliseconds.
        cast_at: i64,
    },
    /// The user cleared or deleted the chat: its messages go, starred ones
    /// aside when `keep_starred`.
    Forgotten { chat: ChatId, keep_starred: bool },
    /// A vote arrived still sealed; it is opened with its poll's secret
    /// before it is kept.
    VoteArrived(SealedVote),
    /// A view-once message was opened here and closed: it cannot be opened
    /// again. Matched by id.
    OpenedOnce { message_id: String },
}

/// One reaction on a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reaction {
    pub(crate) emoji: String,
    /// Who reacted; `None` for this account.
    pub(crate) by: Option<ChatId>,
}

impl MessageChange {
    /// The chat address the change concerns, when it names one.
    pub(crate) fn chat(&self) -> Option<&ChatId> {
        match self {
            Self::Received(message)
            | Self::Sending(message)
            | Self::Copied { copy: message, .. } => Some(&message.chat),
            Self::Edited { chat, .. }
            | Self::Deleted { chat, .. }
            | Self::Removed { chat, .. }
            | Self::Accepted { chat, .. }
            | Self::Rejected { chat, .. }
            | Self::Reacted { chat, .. }
            | Self::Tagged { chat, .. }
            | Self::Forgotten { chat, .. } => Some(chat),
            Self::Progressed { .. }
            | Self::Stamped { .. }
            | Self::MediaSaved { .. }
            | Self::PosterSaved { .. }
            | Self::Starred { .. }
            | Self::Pinned { .. }
            | Self::Voted { .. }
            | Self::VoteArrived(_)
            | Self::OpenedOnce { .. } => None,
        }
    }
}
