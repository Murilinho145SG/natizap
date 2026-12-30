//! A voice note or audio file in its bubble.

use gpui::prelude::*;
use gpui::{App, Div, WeakEntity};
use natizap_protocol::ContentKind;

use super::{Attachments, body, jump_to_quoted, padded};
use crate::items::Bubble;
use crate::rich_text::TextFocus;
use crate::view::{ConversationView, transcribe_button, transcript_block};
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
    let quote = bubble
        .quote
        .as_ref()
        .map(|quote| jump_to_quoted(quote, view, theme, cx));
    // A voice message that opens only once plays in its player, under
    // what it is, and is neither transcribed nor kept.
    if let Some(media) = bubble
        .sealed
        .as_ref()
        .filter(|media| media.fetch.kind == ContentKind::VoiceMessage)
    {
        return Ok(padded(bubble, view, theme, cx)
            .children(quote)
            .child(body(bubble, view, shown, focus, cx))
            .child(render_voice(
                media,
                &shown.voice,
                shown.progress(media),
                meta,
                None,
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
    let voice_note = media.fetch.kind == ContentKind::VoiceMessage;
    let transcript = shown.transcripts.get(&media.fetch.message_id);
    let transcribe = voice_note
        .then(|| transcribe_button(media, transcript, view, theme, cx))
        .flatten();
    let written = voice_note
        .then(|| transcript_block(transcript, theme, cx))
        .flatten();
    Ok(padded(bubble, view, theme, cx)
        .children(quote)
        .child(render_voice(
            media,
            &shown.voice,
            downloading,
            meta,
            transcribe,
            view,
            theme,
        ))
        .children(written))
}
