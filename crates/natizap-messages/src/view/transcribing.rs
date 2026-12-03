//! Transcribing voice notes from the conversation: the line under a note
//! that offers it, says it is under way, then shows what the note says,
//! and the question asked before the speech model's first download.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, SharedString, WeakEntity, Window, div, px, relative, rgb,
};
use natizap_speech::MODEL_MEGABYTES;
use natizap_ui::theme::Theme;
use natizap_ui::{AlertDialog, ButtonVariant, Tr as _, fill};

use super::ConversationView;
use crate::items::MediaView;
use crate::log::Transcript;

impl ConversationView {
    /// Transcribes `media`'s voice note, asking first when the speech
    /// model is not downloaded yet.
    fn ask_to_transcribe(&mut self, media: &MediaView, cx: &mut Context<Self>) {
        let Some(file) = media.file.clone() else {
            return;
        };
        let id = media.fetch.message_id.clone();
        if self.log.read(cx).speech_ready() {
            self.log.update(cx, |log, cx| log.transcribe(id, file, cx));
        } else {
            self.transcribe_asked = Some((id, file));
            cx.notify();
        }
    }

    /// The question asked before the speech model's first download.
    pub(super) fn transcribe_dialog(&self, cx: &mut Context<Self>) -> Option<AlertDialog> {
        let (id, file) = self.transcribe_asked.clone()?;
        let view = cx.weak_entity();
        let close = {
            let view = view.clone();
            move |_: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |view, cx| {
                    view.transcribe_asked = None;
                    cx.notify();
                });
            }
        };
        Some(
            AlertDialog::new(
                cx.tr("Transcribe voice notes on this computer?"),
                close.clone(),
            )
            .description(fill(
                cx.tr(
                    "natizap downloads a {size} MB speech model once. Voice notes are then \
                         turned into text here: their sound never leaves your computer.",
                ),
                &[("size", &MODEL_MEGABYTES.to_string())],
            ))
            .action(cx.tr("Cancel"), ButtonVariant::Ghost, close)
            .action(
                cx.tr("Download and transcribe"),
                ButtonVariant::Primary,
                move |_, cx| {
                    let (id, file): (String, PathBuf) = (id.clone(), file.clone());
                    let _ = view.update(cx, |view, cx| {
                        view.transcribe_asked = None;
                        view.log.update(cx, |log, cx| log.transcribe(id, file, cx));
                    });
                },
            ),
        )
    }
}

/// What sits under voice note `media`: what it says once transcribed, on
/// a block set into the bubble so it reads apart from the player, or a way
/// to have it transcribed once it is downloaded.
pub(crate) fn transcript_line(
    media: &MediaView,
    transcript: Option<&Transcript>,
    view: &WeakEntity<ConversationView>,
    theme: Theme,
    cx: &App,
) -> Option<AnyElement> {
    let line = |text: SharedString| -> Div {
        div()
            .pt_1p5()
            .max_w(px(340.0))
            .text_size(px(13.0))
            .text_color(rgb(theme.muted))
            .child(text)
    };
    let block = |text: SharedString| -> Div {
        line(text)
            .mt_1p5()
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(12.0))
            .bg(rgb(theme.deep))
            .line_height(relative(1.45))
    };
    Some(match transcript {
        Some(Transcript::Done(text)) => block(text.clone().into())
            .text_color(rgb(theme.text))
            .into_any_element(),
        Some(Transcript::Working) => block(cx.tr("Transcribing…").into())
            .italic()
            .into_any_element(),
        Some(Transcript::Fetching) => block(cx.tr("Downloading the speech model…").into())
            .italic()
            .into_any_element(),
        Some(Transcript::Failed) => {
            block(cx.tr("Could not transcribe this note").into()).into_any_element()
        }
        None => {
            media.file.as_ref()?;
            let (media, view) = (media.clone(), view.clone());
            line(cx.tr("Transcribe").into())
                .id(SharedString::from(format!(
                    "transcribe-{}",
                    media.fetch.message_id
                )))
                .text_color(rgb(theme.link))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    let _ = view.update(cx, |view, cx| view.ask_to_transcribe(&media, cx));
                })
                .into_any_element()
        }
    })
}
