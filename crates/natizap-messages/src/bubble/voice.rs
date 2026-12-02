//! A voice note or audio file in its bubble.

use gpui::prelude::*;
use gpui::{App, Div, WeakEntity};
use natizap_protocol::ContentKind;

use super::{Attachments, body, padded};
use crate::items::Bubble;
use crate::rich_text::TextFocus;
use crate::view::{ConversationView, transcript_line};
use crate::voice_view::render_voice;

/// A voice note or audio file's bubble: its time and ticks sit inside the
/// player, as on the phone, since it carries no text. Hands `meta` back
/// for any other bubble.
pub(super) fn voice_shape(
    bubble: &Bubble,
    view: &WeakEntity<ConversationView>,
    shown: &Attachments,
    focus: &TextFocus,
    meta: Div,
    cx: &App,
) -> Result<Div, Div> {
    let theme = shown.theme;
    // A voice message that opens only once plays in its player, under
    // what it is, and is neither transcribed nor kept.
    if let Some(media) = bubble
        .sealed
        .as_ref()
        .filter(|media| media.fetch.kind == ContentKind::VoiceMessage)
    {
        return Ok(padded(bubble, view, theme, cx)
            .child(body(bubble, view, shown, focus, cx))
            .child(render_voice(
                media,
                &shown.voice,
                shown.progress(media),
                meta,
                view,
                theme,
            )));
    }
    let Some(media) = bubble.media.as_ref().filter(|media| {
        matches!(
            media.fetch.kind,
            ContentKind::VoiceMessage | ContentKind::Audio
        )
    }) else {
        return Err(meta);
    };
    let downloading = shown.progress(media);
    // Only voice notes are said to be transcribed; audio files are often
    // music.
    let transcript = (media.fetch.kind == ContentKind::VoiceMessage)
        .then(|| {
            transcript_line(
                media,
                shown.transcripts.get(&media.fetch.message_id),
                view,
                theme,
                cx,
            )
        })
        .flatten();
    Ok(padded(bubble, view, theme, cx)
        .child(render_voice(
            media,
            &shown.voice,
            downloading,
            meta,
            view,
            theme,
        ))
        .children(transcript))
}
