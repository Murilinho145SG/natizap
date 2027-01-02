//! Sending photos, videos, voice notes, audio, documents and stickers.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::io::AsyncReadExt as _;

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
    /// The sound that went with it, for a sticker that has one.
    pub sound: Option<Media>,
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
    /// The sound a sticker plays, on WhatsApp's servers too.
    pub sound: Option<Media>,
}

/// Sends `forward` to `to`, marked as forwarded. A file is not uploaded
/// again: the message points at the copy already on WhatsApp's servers, as
/// the phone does. Only a channel's goes up anew, encrypted as chats want
/// it; the answer then says where it lives.
pub(crate) async fn forward(
    client: Arc<Client>,
    to: Jid,
    forward: Forward,
) -> Result<(String, Option<Media>), ActionError> {
    let mut context = wa::ContextInfo::default();
    context.is_forwarded = Some(true);
    context.forwarding_score = Some(1);
    let mut uploaded = None;
    let mut message = match forward.media {
        Some(media) if media.is_encrypted() => {
            media_message(forward.kind, &media, forward.text, None)
        }
        Some(media) => {
            let bytes = crate::media::download(client.clone(), forward.kind, media.clone()).await?;
            let outgoing = outgoing(forward.kind, media, bytes);
            let (media, fresh) = upload(&client, outgoing).await?;
            let message = media_message(forward.kind, &media, forward.text, Some(fresh));
            uploaded = Some(media);
            message
        }
        None => wa::Message::text(forward.text.unwrap_or_default()),
    };
    message.set_context_info(context);
    if let Some(sound) = forward.sound {
        add_sound(&mut message, &sound, None);
    }
    let sent = client
        .send_message(to, wrap_sticker(message))
        .await
        .map_err(|error| ActionError::Rejected(error.to_string()))?;
    Ok((sent.message_id.into_string(), uploaded))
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
        .send_message(to, wrap_sticker(message))
        .await
        .map_err(|error| rejected(&error))?;
    Ok(SentMedia {
        id: sent.message_id.into_string(),
        media,
        sound: None,
    })
}

/// A file already sent or received, to send again: what WhatsApp's servers
/// hold, and this computer's copy.
pub(crate) struct Kept {
    pub(crate) media: Media,
    pub(crate) file: Option<PathBuf>,
}

/// Sends `kept` to `to` again, as a `kind` message of this account's own,
/// not marked as forwarded, replying to `reply`; a sticker takes its
/// `sound` along. A file is
/// not uploaded again while WhatsApp's servers still hold it; once its link
/// expired it goes up again from this computer's copy, so the answer says
/// where it now lives.
pub(crate) async fn send_again(
    client: Arc<Client>,
    to: Jid,
    kind: ContentKind,
    kept: Kept,
    sound: Option<Kept>,
    reply: Option<Reply>,
) -> Result<SentMedia, ActionError> {
    let moves = kind == ContentKind::Sticker && moves(kept.file.as_deref()).await;
    let (media, fresh) = standing(&client, kind, kept).await?;
    let mut message = media_message(kind, &media, None, fresh);
    if let Some(sticker) = message.sticker_message.as_option_mut().filter(|_| moves) {
        // Phones show its first frame alone without it.
        sticker.is_animated = Some(true);
    }
    if let Some(reply) = reply {
        message.set_context_info(reply_context(&client, reply)?);
    }
    let sound = match sound {
        Some(sound) => match standing(&client, ContentKind::Audio, sound).await {
            Ok((sound, fresh)) => {
                add_sound(&mut message, &sound, fresh);
                Some(sound)
            }
            // The picture is still worth sending.
            Err(error) => {
                tracing::warn!(%error, "a sticker goes without its sound");
                None
            }
        },
        None => None,
    };
    let sent = client
        .send_message(to, wrap_sticker(message))
        .await
        .map_err(|error| ActionError::Rejected(error.to_string()))?;
    Ok(SentMedia {
        id: sent.message_id.into_string(),
        media,
        sound,
    })
}

/// Whether the sticker in `file` is an animated WebP; not when it is not
/// here to tell.
async fn moves(file: Option<&Path>) -> bool {
    let Some(file) = file else {
        return false;
    };
    let mut head = [0; WEBP_HEAD];
    let read = async {
        let mut file = tokio::fs::File::open(file).await?;
        file.read_exact(&mut head).await
    };
    read.await.is_ok() && is_animated_webp(&head)
}

/// How much of a WebP file tells whether it is animated.
const WEBP_HEAD: usize = 21;

/// Whether `head`, the start of a file, is an animated WebP's: one in the
/// extended format with the animation flag up.
fn is_animated_webp(head: &[u8; WEBP_HEAD]) -> bool {
    head.starts_with(b"RIFF") && head[8..16] == *b"WEBPVP8X" && head[20] & 0b10 != 0
}

/// `kept` where WhatsApp's servers hold it: as it is while its link works,
/// uploaded again from this computer's copy once it expired.
pub(crate) async fn standing(
    client: &Client,
    kind: ContentKind,
    kept: Kept,
) -> Result<(Media, Option<Fresh>), ActionError> {
    let Kept { media, file } = kept;
    if !media.link_expired() {
        return Ok((media, None));
    }
    // Files kept for long point at copies WhatsApp's servers no longer
    // hold: the phone shows them from its own copy, anyone else could not
    // download them.
    let file = file.ok_or_else(|| ActionError::Rejected(GONE.to_owned()))?;
    let bytes = tokio::fs::read(&file)
        .await
        .map_err(|_| ActionError::Rejected(GONE.to_owned()))?;
    let (media, fresh) = upload(client, outgoing(kind, media, bytes)).await?;
    Ok((media, Some(fresh)))
}

/// The file `media` describes, whose `bytes` are here, to upload again.
fn outgoing(kind: ContentKind, media: Media, bytes: Vec<u8>) -> Outgoing {
    Outgoing {
        kind,
        bytes,
        mime: media.mime.unwrap_or_else(|| {
            match kind {
                ContentKind::Photo => "image/jpeg",
                ContentKind::Sticker => "image/webp",
                ContentKind::VoiceMessage | ContentKind::Audio => "audio/ogg; codecs=opus",
                ContentKind::Document => "application/octet-stream",
                _ => "video/mp4",
            }
            .to_owned()
        }),
        file_name: media.file_name,
        caption: None,
        thumbnail: media.thumbnail,
        width: media.width,
        height: media.height,
        seconds: media.seconds,
        waveform: media.waveform,
        view_once: false,
        gif: media.gif,
        round: media.round,
    }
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
        copy_id: None,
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

/// Gives the sticker in `message` the sound it plays when opened; any other
/// message has none to give it to.
fn add_sound(message: &mut wa::Message, sound: &Media, fresh: Option<Fresh>) {
    let audio = media_message(ContentKind::Audio, sound, None, fresh)
        .audio_message
        .into_option();
    if let Some(sticker) = message.sticker_message.as_option_mut() {
        sticker.audio =
            audio.map(|audio| wa::message::sticker_message::Audio::AudioMessage(Box::new(audio)));
    }
}

/// `message` in the wrapper stickers with a sound, or Lottie ones, go in,
/// when it is one; any other as it is. Its context goes in before, on the
/// sticker itself.
fn wrap_sticker(message: wa::Message) -> wa::Message {
    let Some(sticker) = message.sticker_message.as_option() else {
        return message;
    };
    let (sounds, lottie) = (sticker.audio.is_some(), sticker.is_lottie == Some(true));
    if !sounds && !lottie {
        return message;
    }
    let mut inside = wa::message::FutureProofMessage::default();
    inside.message = MessageField::some(message);
    let mut wrapped = wa::Message::default();
    if sounds {
        wrapped.audio_sticker_message = MessageField::some(inside);
    } else {
        wrapped.lottie_sticker_message = MessageField::some(inside);
    }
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
        let sent = wrap_sticker(media_message(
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
    fn an_animated_webp_is_told_by_its_head() {
        let head = |format: &[u8; 4], flags: u8| {
            let mut head = [0; WEBP_HEAD];
            head[..4].copy_from_slice(b"RIFF");
            head[8..12].copy_from_slice(b"WEBP");
            head[12..16].copy_from_slice(format);
            head[20] = flags;
            head
        };
        // Clear pixels and an animation; clear pixels alone; a plain file,
        // where the same byte is part of the picture.
        assert!(is_animated_webp(&head(b"VP8X", 0b1_0010)));
        assert!(!is_animated_webp(&head(b"VP8X", 0b1_0000)));
        assert!(!is_animated_webp(&head(b"VP8 ", 0b10)));
    }

    #[test]
    fn a_webp_sticker_goes_out_bare() {
        let sent = wrap_sticker(media_message(
            ContentKind::Sticker,
            &sticker("image/webp"),
            None,
            None,
        ));
        let sticker = sent.sticker_message.as_option();
        assert!(sticker.is_some_and(|sticker| sticker.is_lottie.is_none()));
    }

    #[test]
    fn a_stickers_sound_goes_out_with_it_and_reads_back() {
        for mime in ["image/webp", "application/was"] {
            let mut sent = media_message(ContentKind::Sticker, &sticker(mime), None, None);
            let sound = Media {
                mime: Some("audio/ogg; codecs=opus".into()),
                seconds: Some(2),
                direct_path: "/v/sound".into(),
                ..sticker(mime)
            };
            add_sound(&mut sent, &sound, None);
            let sent = wrap_sticker(sent);
            assert!(sent.audio_sticker_message.as_option().is_some());
            let read = crate::Content::of(&sent);
            assert_eq!(
                read.as_ref().map(|read| read.kind),
                Some(ContentKind::Sticker)
            );
            assert_eq!(
                read.and_then(|read| read.extra),
                Some(crate::Extra::Sound(Box::new(sound)))
            );
        }
    }
}
