//! Channels (WhatsApp's newsletters): the ones the account follows, their
//! posts, reacting to them, and following, leaving and muting channels.
//! Posts are not end-to-end encrypted and are fetched on request, not
//! pushed like chat messages.

use gpui::{App, Task};
use whatsapp_rust::features::NewsletterMessageAssociationType as Association;
use whatsapp_rust::http::HttpRequest;
use whatsapp_rust::prelude::{MessageExt as _, wa};
use whatsapp_rust::{NewsletterMessage, NewsletterMetadata, NewsletterVerification};

use crate::actions::jid;
use crate::{ActionError, ChatId, Content, Media, Protocol};

/// A channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    /// Its address (`…@newsletter`).
    pub id: ChatId,
    /// Its name.
    pub name: String,
    /// What it says about itself.
    pub description: Option<String>,
    /// How many people follow it; zero while not known, as a channel
    /// followed has this account at least.
    pub followers: u64,
    /// WhatsApp verified who runs it.
    pub verified: bool,
    /// The code in its invite link, `whatsapp.com/channel/<code>`.
    pub invite: Option<String>,
    /// The account muted its updates.
    pub muted: bool,
    /// The path of its picture on WhatsApp's picture server, the small
    /// preview when there is one; `None` when it has no picture.
    pub picture: Option<String>,
}

impl Channel {
    fn of(metadata: NewsletterMetadata) -> Self {
        Self {
            id: ChatId::new(&metadata.jid.to_string()),
            name: metadata.name,
            description: metadata.description.filter(|text| !text.trim().is_empty()),
            followers: metadata.subscriber_count,
            verified: metadata.verification == NewsletterVerification::Verified,
            invite: metadata.invite_code,
            muted: metadata.muted.unwrap_or(false),
            picture: metadata.preview_url.or(metadata.picture_url),
        }
    }
}

/// A channel's post.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelPost {
    /// The server's number for it, rising with each post; also where an
    /// earlier page of posts starts.
    pub server_id: u64,
    /// When it was posted, in Unix seconds.
    pub sent_at: i64,
    /// What it says; `None` once its channel took it back.
    pub content: Option<Content>,
    /// Each reaction and how many people chose it, most chosen first.
    pub reactions: Vec<(String, u64)>,
    /// It was edited after it was posted.
    pub edited: bool,
    /// The photo or video of another post again, in high quality or another
    /// encoding: not a post to show beside that one.
    pub copy: bool,
}

impl ChannelPost {
    fn of(message: NewsletterMessage) -> Self {
        let mut reactions: Vec<(String, u64)> = message
            .reactions
            .into_iter()
            .map(|reaction| (reaction.code, reaction.count))
            .collect();
        reactions.sort_by_key(|reaction| std::cmp::Reverse(reaction.1));
        Self {
            server_id: message.server_id,
            sent_at: i64::try_from(message.original_timestamp.unwrap_or(message.timestamp))
                .unwrap_or(i64::MAX),
            content: message.message.as_ref().and_then(content),
            copy: message.message_association_type.is_some_and(is_copy),
            reactions,
            edited: message.last_edit_timestamp_ms.is_some(),
        }
    }
}

/// What `post` says, with its file, which channels send unencrypted.
fn content(post: &wa::Message) -> Option<Content> {
    let mut content = Content::of(post)?;
    content.media = content
        .media
        .or_else(|| Media::of_post(post.get_base_message()));
    Some(content)
}

fn is_copy(association: Association) -> bool {
    match association {
        Association::HdImageDualUpload
        | Association::HdVideoDualUpload
        | Association::HevcVideoDualUpload
        | Association::MotionPhoto => true,
        // Encodings the library does not name yet.
        Association::Other(other) => other.ends_with("dual_upload"),
        _ => false,
    }
}

impl Protocol {
    /// The channels the account follows.
    pub fn channels(&self, cx: &App) -> Task<Result<Vec<Channel>, ActionError>> {
        self.connection.run(cx, |client| async move {
            client
                .newsletter()
                .list_subscribed()
                .await
                .map(|channels| channels.into_iter().map(Channel::of).collect())
                .map_err(|error| ActionError::refused(&error))
        })
    }

    /// What WhatsApp says of `channel` alone, its follower count included,
    /// which [`Protocol::channels`] comes without.
    pub fn channel(&self, channel: &ChatId, cx: &App) -> Task<Result<Channel, ActionError>> {
        let channel = match jid(channel) {
            Ok(channel) => channel,
            Err(error) => return Task::ready(Err(error)),
        };
        self.connection.run(cx, move |client| async move {
            client
                .newsletter()
                .get_metadata(&channel)
                .await
                .map(Channel::of)
                .map_err(|error| ActionError::refused(&error))
        })
    }

    /// Downloads the channel picture at `path`, a [`Channel::picture`].
    /// Channel pictures are not end-to-end encrypted.
    pub fn channel_picture(&self, path: &str, cx: &App) -> Task<Result<Vec<u8>, ActionError>> {
        let Some(url) = picture_url(path) else {
            return Task::ready(Err(ActionError::Rejected(
                "the channel's picture is not on WhatsApp's picture server".to_owned(),
            )));
        };
        self.connection.run(cx, move |client| async move {
            let response = client
                .http_client()
                .execute(HttpRequest::get(url))
                .await
                .map_err(|error| ActionError::Rejected(error.to_string()))?;
            if !(200..300).contains(&response.status_code) {
                return Err(ActionError::Rejected(format!(
                    "the picture server answered {}",
                    response.status_code
                )));
            }
            Ok(response.body)
        })
    }

    /// Up to `count` of `channel`'s posts, newest first, posted before the
    /// post numbered `before` when given.
    pub fn channel_posts(
        &self,
        channel: &ChatId,
        before: Option<u64>,
        count: u32,
        cx: &App,
    ) -> Task<Result<Vec<ChannelPost>, ActionError>> {
        let channel = match jid(channel) {
            Ok(channel) => channel,
            Err(error) => return Task::ready(Err(error)),
        };
        self.connection.run(cx, move |client| async move {
            let mut posts: Vec<ChannelPost> = client
                .newsletter()
                .get_messages(channel, count, before)
                .await
                .map_err(|error| ActionError::Rejected(error.to_string()))?
                .into_iter()
                .map(ChannelPost::of)
                .collect();
            posts.sort_by_key(|post| std::cmp::Reverse(post.server_id));
            Ok(posts)
        })
    }

    /// Reacts to `channel`'s post `server_id` with `emoji`, or takes the
    /// account's reaction back when `emoji` is empty.
    pub fn react_to_post(
        &self,
        channel: &ChatId,
        server_id: u64,
        emoji: String,
        cx: &App,
    ) -> Task<Result<(), ActionError>> {
        let channel = match jid(channel) {
            Ok(channel) => channel,
            Err(error) => return Task::ready(Err(error)),
        };
        self.connection.run(cx, move |client| async move {
            client
                .newsletter()
                .send_reaction_raw(&channel, server_id, &emoji)
                .await
                .map(|_| ())
                .map_err(|error| ActionError::Rejected(error.to_string()))
        })
    }

    /// Follows the channel whose invite link carries `invite`.
    pub fn follow_channel(&self, invite: String, cx: &App) -> Task<Result<Channel, ActionError>> {
        self.connection.run(cx, move |client| async move {
            let newsletter = client.newsletter();
            let found = newsletter
                .get_metadata_by_invite(&invite)
                .await
                .map_err(|error| ActionError::Rejected(error.to_string()))?;
            newsletter
                .join(&found.jid)
                .await
                .map(Channel::of)
                .map_err(|error| ActionError::Rejected(error.to_string()))
        })
    }

    /// Stops following `channel`.
    pub fn unfollow_channel(&self, channel: &ChatId, cx: &App) -> Task<Result<(), ActionError>> {
        let channel = match jid(channel) {
            Ok(channel) => channel,
            Err(error) => return Task::ready(Err(error)),
        };
        self.connection.run(cx, move |client| async move {
            client
                .newsletter()
                .leave(&channel)
                .await
                .map_err(|error| ActionError::Rejected(error.to_string()))
        })
    }

    /// Mutes `channel`'s updates, or unmutes them.
    pub fn mute_channel(
        &self,
        channel: &ChatId,
        muted: bool,
        cx: &App,
    ) -> Task<Result<(), ActionError>> {
        let channel = match jid(channel) {
            Ok(channel) => channel,
            Err(error) => return Task::ready(Err(error)),
        };
        self.connection.run(cx, move |client| async move {
            client
                .newsletter()
                .set_follower_mute(&channel, muted)
                .await
                .map_err(|error| ActionError::Rejected(error.to_string()))
        })
    }
}

/// Where the channel picture at `path` is downloaded from. `path` comes from
/// the network, and one that does not start with a slash would run into the
/// host's name and lead to another server.
fn picture_url(path: &str) -> Option<String> {
    let sound = path.starts_with('/') && path.chars().all(|c| c.is_ascii_graphic());
    sound.then(|| format!("https://pps.whatsapp.net{path}"))
}

/// The invite code in a channel link (`https://whatsapp.com/channel/<code>`),
/// or the text itself when it is a bare code.
#[must_use]
pub fn channel_invite(link: &str) -> Option<String> {
    let link = link.trim();
    let code = match link.split_once("/channel/") {
        Some((_, rest)) => rest,
        None if !link.contains('/') && !link.contains(' ') => link,
        None => return None,
    };
    let code: String = code
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    (code.len() >= 8).then_some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A photo as a channel posts it: with a hash, and no key.
    fn photo() -> wa::Message {
        let mut message = wa::Message::default();
        let image = message.image_message.get_or_insert_default();
        image.direct_path = Some("/o1/photo".into());
        image.file_sha256 = Some(vec![1; 32]);
        image.caption = Some("The garden today".into());
        message
    }

    #[test]
    fn a_post_keeps_its_unencrypted_photo() {
        let read = content(&photo());
        let media = read.as_ref().and_then(|content| content.media.as_ref());
        assert_eq!(
            media.map(|media| (media.direct_path.as_str(), media.media_key.len())),
            Some(("/o1/photo", 0))
        );
        assert_eq!(
            read.and_then(|content| content.text).as_deref(),
            Some("The garden today")
        );
    }

    #[test]
    fn a_chat_takes_no_unencrypted_photo() {
        assert_eq!(
            Content::of(&photo()).and_then(|content| content.media),
            None
        );
    }

    #[test]
    fn the_same_photo_in_another_quality_is_a_copy() {
        assert!(is_copy(Association::HdImageDualUpload));
        assert!(is_copy(Association::Other("av1_video_dual_upload".into())));
        assert!(!is_copy(Association::MediaPoll));
    }

    #[test]
    fn pictures_only_come_from_the_picture_server() {
        assert_eq!(
            picture_url("/v/t61/a.jpg?oe=1").as_deref(),
            Some("https://pps.whatsapp.net/v/t61/a.jpg?oe=1")
        );
        for elsewhere in [
            "",
            ".example.com/a",
            "@example.com/a",
            ":80/a",
            "/a b",
            "/a\r\nX: 1",
        ] {
            assert_eq!(picture_url(elsewhere), None, "{elsewhere:?}");
        }
    }

    #[test]
    fn reads_the_code_of_a_channel_link() {
        assert_eq!(
            channel_invite("https://whatsapp.com/channel/0029VaABCDEFGHIJ1234?x=1").as_deref(),
            Some("0029VaABCDEFGHIJ1234")
        );
        assert_eq!(
            channel_invite("0029VaABCDEFGHIJ1234").as_deref(),
            Some("0029VaABCDEFGHIJ1234")
        );
        assert_eq!(channel_invite("https://example.com/page"), None);
        assert_eq!(channel_invite("oi tudo bem"), None);
    }
}
