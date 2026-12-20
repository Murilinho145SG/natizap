//! Sending photos, videos, voice notes, audio, documents and stickers.

use std::sync::Arc;

use whatsapp_rust::Jid;
use whatsapp_rust::prelude::{Client, MessageBuilderExt as _, MessageExt as _, MessageField, wa};
use whatsapp_rust::upload::UploadOptions;
use whatsapp_rust::wacore::download::MediaType;

use crate::actions::{ActionError, Reply, reply_context};
use crate::{ContentKind, Media};

/// A file to send, with what the other side shows before downloading it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    /// What it is; text, locations, contacts and polls are not files.
    pub kind: ContentKind,
    /// The file itself.
    pub bytes: Vec<u8>,
    /// MIME type, e.g. `image/jpeg`.
    pub mime: String,
    /// The name documents are shown and saved under.
    pub file_name: Option<String>,
    /// Text under a photo, video or document.
    pub caption: Option<String>,
    /// A small JPEG preview, for photos, videos and documents.
    pub thumbnail: Option<Vec<u8>>,
    /// Width in pixels, for photos, videos and stickers.
    pub width: Option<u32>,
    /// Height in pixels, for photos, videos and stickers.
    pub height: Option<u32>,
    /// Length in seconds, for videos and sound.
    pub seconds: Option<u32>,
    /// Loudness bars of a voice note, 0 to 100 each.
    pub waveform: Option<Vec<u8>>,
    /// A photo, video or voice message the other side may open only once.
    pub view_once: bool,
    /// A video to play as a GIF: silent, looping, started on sight.
    pub gif: bool,
    /// A video note: a short round video, played inside a circle.
    pub round: bool,
}

/// A file WhatsApp accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentMedia {
    /// WhatsApp's id for the message.
    pub id: String,
    /// Where the file now lives, as a received message would describe it.
    pub media: Media,
}

/// A message to send again to another chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forward {
    /// What it carries.
    pub kind: ContentKind,
    /// Its text or caption.
    pub text: Option<String>,
    /// Its file, already on WhatsApp's servers; `None` for text.
    pub media: Option<Media>,
}

/// Sends `forward` to `to`, marked as forwarded. A file is not uploaded
/// again: the message points at the copy already on WhatsApp's servers, as
/// the phone does.
pub(crate) async fn forward(
    client: Arc<Client>,
    to: Jid,
    forward: Forward,
) -> Result<String, ActionError> {
    let mut context = wa::ContextInfo::default();
    context.is_forwarded = Some(true);
    context.forwarding_score = Some(1);
    let mut message = match forward.media {
        Some(media) => media_message(forward.kind, &media, forward.text, None),
        None => wa::Message::text(forward.text.unwrap_or_default()),
    };
    message.set_context_info(context);
    let sent = client
        .send_message(to, wrap_lottie(message))
        .await
        .map_err(|error| ActionError::Rejected(error.to_string()))?;
    Ok(sent.message_id.into_string())
}

pub(crate) async fn send(
    client: Arc<Client>,
    to: Jid,
    mut outgoing: Outgoing,
    reply: Option<Reply>,
) -> Result<SentMedia, ActionError> {
    let rejected = |error: &dyn std::fmt::Display| ActionError::Rejected(error.to_string());
    let (kind, caption, view_once) = (outgoing.kind, outgoing.caption.take(), outgoing.view_once);
    let (media, fresh) = upload(&client, outgoing).await?;
    let mut message = media_message(kind, &media, caption, Some(fresh));
    if let Some(reply) = reply {
        message.set_context_info(reply_context(&client, reply)?);
    }
    if view_once {
        message = seal_once(message);
    }
    let sent = client
        .send_message(to, wrap_lottie(message))
        .await
        .map_err(|error| rejected(&error))?;
    Ok(SentMedia {
        id: sent.message_id.into_string(),
        media,
    })
}

/// Sends the file `media` describes to `to` again, as a `kind` message of
/// this account's own, not marked as forwarded. The file is not uploaded
/// again while WhatsApp's servers still hold it; once its link expired it
/// goes up again from `file`, this computer's copy, so the answer says
/// where it now lives.
pub(crate) async fn send_again(
    client: Arc<Client>,
    to: Jid,
    kind: ContentKind,
    media: Media,
    file: Option<std::path::PathBuf>,
) -> Result<SentMedia, ActionError> {
    if !media.link_expired() {
        let message = wrap_lottie(media_message(kind, &media, None, None));
        return client
            .send_message(to, message)
            .await
            .map(|sent| SentMedia {
                id: sent.message_id.into_string(),
                media,
            })
            .map_err(|error| ActionError::Rejected(error.to_string()));
    }
    // Files kept for long point at copies WhatsApp's servers no longer
    // hold: the phone shows them from its own copy, anyone else could not
    // download them.
    let file = file.ok_or_else(|| ActionError::Rejected(GONE.to_owned()))?;
    let bytes = tokio::fs::read(&file)
        .await
        .map_err(|_| ActionError::Rejected(GONE.to_owned()))?;
    let outgoing = Outgoing {
        kind,
        bytes,
        mime: media.mime.clone().unwrap_or_else(|| {
            match kind {
                ContentKind::Sticker => "image/webp",
                _ => "video/mp4",
            }
            .to_owned()
        }),
        file_name: None,
        caption: None,
        thumbnail: media.thumbnail.clone(),
        width: media.width,
        height: media.height,
        seconds: media.seconds,
        waveform: None,
        view_once: false,
        gif: media.gif,
        round: media.round,
    };
    send(client, to, outgoing, None).await
}

/// Why a file whose link expired cannot be sent without its copy here.
const GONE: &str = "the file is no longer on WhatsApp's servers and its copy is not here";

/// Uploads `outgoing`'s file, encrypted, to WhatsApp's servers: what a
/// message pointing at it needs.
pub(crate) async fn upload(
    client: &Client,
    mut outgoing: Outgoing,
) -> Result<(Media, Fresh), ActionError> {
    let rejected = |error: &dyn std::fmt::Display| ActionError::Rejected(error.to_string());
    let media_type = match outgoing.kind {
        ContentKind::Photo => MediaType::Image,
        ContentKind::Video => MediaType::Video,
        ContentKind::VoiceMessage | ContentKind::Audio => MediaType::Audio,
        ContentKind::Sticker => MediaType::Sticker,
        _ => MediaType::Document,
    };
    // Moved, not copied: a video can be large.
    let bytes = std::mem::take(&mut outgoing.bytes);
    let upload = client
        .upload(bytes, media_type, UploadOptions::default())
        .await
        .map_err(|error| rejected(&error))?;
    let media = Media {
        mime: Some(outgoing.mime.clone()),
        file_name: outgoing.file_name.clone(),
        size: Some(upload.file_length),
        width: outgoing.width,
        height: outgoing.height,
        seconds: outgoing.seconds,
        thumbnail: outgoing.thumbnail.clone(),
        hd_thumbnail: None,
        waveform: outgoing.waveform.clone(),
        pages: None,
        gif: outgoing.gif,
        round: outgoing.round,
        direct_path: upload.direct_path.clone(),
        media_key: upload.media_key.to_vec(),
        file_sha256: upload.file_sha256.to_vec(),
        file_enc_sha256: upload.file_enc_sha256.to_vec(),
    };
    let fresh = Fresh {
        url: upload.url,
        timestamp: upload.media_key_timestamp,
        sidecar: upload.streaming_sidecar,
    };
    Ok((media, fresh))
}

/// `message` as a view-once message: the flag on its photo, video or
/// sound, and the wrapper older phones look for, as WhatsApp Web sends it.
fn seal_once(mut message: wa::Message) -> wa::Message {
    if let Some(image) = message.image_message.as_option_mut() {
        image.view_once = Some(true);
    }
    if let Some(video) = message.video_message.as_option_mut() {
        video.view_once = Some(true);
    }
    if let Some(audio) = message.audio_message.as_option_mut() {
        audio.view_once = Some(true);
    }
    let mut sealed = wa::Message::default();
    sealed.view_once_message = MessageField::some({
        let mut wrapper = wa::message::FutureProofMessage::default();
        wrapper.message = MessageField::some(message);
        wrapper
    });
    sealed
}

/// `message` in the wrapper Lottie stickers go in, when it is one; any
/// other as it is. Its context goes in before, on the sticker itself.
fn wrap_lottie(message: wa::Message) -> wa::Message {
    let lottie = message
        .sticker_message
        .as_option()
        .is_some_and(|sticker| sticker.is_lottie == Some(true));
    if !lottie {
        return message;
    }
    let mut inside = wa::message::FutureProofMessage::default();
    inside.message = MessageField::some(message);
    let mut wrapped = wa::Message::default();
    wrapped.lottie_sticker_message = MessageField::some(inside);
    wrapped
}

/// What only a fresh upload knows; a forwarded file goes without.
pub(crate) struct Fresh {
    url: String,
    timestamp: i64,
    sidecar: Option<Vec<u8>>,
}

/// The message carrying the file `media` describes, as a `kind` message
/// with `caption`.
pub(crate) fn media_message(
    kind: ContentKind,
    media: &Media,
    caption: Option<String>,
    fresh: Option<Fresh>,
) -> wa::Message {
    let m = media.clone();
    let (url, timestamp, sidecar) = match fresh {
        Some(fresh) => (Some(fresh.url), Some(fresh.timestamp), fresh.sidecar),
        None => (None, None, None),
    };
    let mut message = wa::Message::default();
    match kind {
        ContentKind::Photo => {
            message.image_message = MessageField::some({
                let mut proto = wa::message::ImageMessage::default();
                proto.url = url;
                proto.mimetype = m.mime;
                proto.caption = caption;
                proto.file_sha256 = Some(m.file_sha256);
                proto.file_length = m.size;
                proto.height = m.height;
                proto.width = m.width;
                proto.media_key = Some(m.media_key);
                proto.file_enc_sha256 = Some(m.file_enc_sha256);
                proto.direct_path = Some(m.direct_path);
                proto.media_key_timestamp = timestamp;
                proto.jpeg_thumbnail = m.thumbnail;
                proto
            });
        }
        ContentKind::Video => {
            let round = m.round;
            let video = MessageField::some(video_proto(m, caption, (url, timestamp, sidecar)));
            // A video note goes in a field of its own, as the phone sends
            // it; the same video in `video_message` plays as a plain one.
            if round {
                message.ptv_message = video;
            } else {
                message.video_message = video;
            }
        }
        ContentKind::VoiceMessage | ContentKind::Audio => {
            message.audio_message = MessageField::some({
                let mut proto = wa::message::AudioMessage::default();
                proto.url = url;
                proto.mimetype = m.mime;
                proto.file_sha256 = Some(m.file_sha256);
                proto.file_length = m.size;
                proto.seconds = m.seconds;
                proto.ptt = Some(kind == ContentKind::VoiceMessage);
                proto.media_key = Some(m.media_key);
                proto.file_enc_sha256 = Some(m.file_enc_sha256);
                proto.direct_path = Some(m.direct_path);
                proto.media_key_timestamp = timestamp;
                proto.streaming_sidecar = sidecar;
                proto.waveform = m.waveform;
                proto
            });
        }
        ContentKind::Sticker => {
            message.sticker_message = MessageField::some({
                let mut proto = wa::message::StickerMessage::default();
                proto.is_lottie = m.is_lottie().then_some(true);
                proto.is_animated = proto.is_lottie;
                proto.url = url;
                proto.file_sha256 = Some(m.file_sha256);
                proto.file_enc_sha256 = Some(m.file_enc_sha256);
                proto.media_key = Some(m.media_key);
                proto.mimetype = m.mime;
                proto.height = m.height;
                proto.width = m.width;
                proto.direct_path = Some(m.direct_path);
                proto.file_length = m.size;
                proto.media_key_timestamp = timestamp;
                proto
            });
        }
        // Anything else goes as a document, which takes any file.
        _ => {
            message.document_message = MessageField::some({
                let mut proto = wa::message::DocumentMessage::default();
                proto.url = url;
                proto.mimetype = m.mime;
                proto.title.clone_from(&m.file_name);
                proto.file_sha256 = Some(m.file_sha256);
                proto.file_length = m.size;
                proto.media_key = Some(m.media_key);
                proto.file_name = m.file_name;
                proto.file_enc_sha256 = Some(m.file_enc_sha256);
                proto.direct_path = Some(m.direct_path);
                proto.media_key_timestamp = timestamp;
                proto.jpeg_thumbnail = m.thumbnail;
                proto.caption = caption;
                proto
            });
        }
    }
    message
}

/// The video `m` describes, with `caption`, and what only a fresh upload
/// knows: its link, when its key was made and its streaming sidecar.
fn video_proto(
    m: Media,
    caption: Option<String>,
    (url, timestamp, sidecar): (Option<String>, Option<i64>, Option<Vec<u8>>),
) -> wa::message::VideoMessage {
    let mut proto = wa::message::VideoMessage::default();
    proto.url = url;
    proto.mimetype = m.mime;
    proto.file_sha256 = Some(m.file_sha256);
    proto.file_length = m.size;
    proto.seconds = m.seconds;
    proto.media_key = Some(m.media_key);
    proto.caption = caption;
    proto.height = m.height;
    proto.width = m.width;
    proto.file_enc_sha256 = Some(m.file_enc_sha256);
    proto.direct_path = Some(m.direct_path);
    proto.media_key_timestamp = timestamp;
    proto.jpeg_thumbnail = m.thumbnail;
    proto.streaming_sidecar = sidecar;
    proto.gif_playback = m.gif.then_some(true);
    proto
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sticker(mime: &str) -> Media {
        Media {
            mime: Some(mime.to_owned()),
            direct_path: "/v/sticker".into(),
            media_key: vec![1; 32],
            file_sha256: vec![2; 32],
            file_enc_sha256: vec![3; 32],
            ..Media::default()
        }
    }

    #[test]
    fn a_lottie_sticker_goes_out_wrapped_and_reads_back_as_one() {
        let sent = wrap_lottie(media_message(
            ContentKind::Sticker,
            &sticker("application/was"),
            None,
            None,
        ));
        assert!(sent.sticker_message.as_option().is_none());
        let read = Media::of(sent.get_base_message());
        assert!(read.is_some_and(|media| media.is_lottie()));
    }

    #[test]
    fn a_webp_sticker_goes_out_bare() {
        let sent = wrap_lottie(media_message(
            ContentKind::Sticker,
            &sticker("image/webp"),
            None,
            None,
        ));
        let sticker = sent.sticker_message.as_option();
        assert!(sticker.is_some_and(|sticker| sticker.is_lottie.is_none()));
    }
}
