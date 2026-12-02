//! Voice notes turned into text on this computer: the speech model is
//! downloaded once, when the user agrees, and each note is transcribed
//! once and kept.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{AppContext as _, Context, Task};
use natizap_playback::Heard;
use natizap_speech::SAMPLE_RATE;

use super::backlog::read;
use super::{Aside, Input, MessageLog};
use crate::store::MessageStore;

/// Where a voice note's transcript stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Transcript {
    /// The speech model is downloading, for this note.
    Fetching,
    /// The model is listening.
    Working,
    Done(String),
    /// The model could not make it out, or could not run.
    Failed,
}

impl MessageLog {
    /// Reads the transcripts kept from before.
    pub(super) fn load_transcripts(path: PathBuf, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let kept = cx
                .background_spawn(async move { read(&path, MessageStore::transcripts) })
                .await;
            let _ = this.update(cx, |log, cx| {
                let mut transcripts = (*log.transcripts).clone();
                for (id, text) in kept {
                    transcripts.insert(id, Transcript::Done(text));
                }
                log.transcripts = Arc::new(transcripts);
                cx.notify();
            });
        })
    }

    /// Every voice note's transcript, by message id.
    pub(crate) fn transcripts(&self) -> &Arc<HashMap<String, Transcript>> {
        &self.transcripts
    }

    /// Whether the speech model is downloaded, so transcribing needs no
    /// asking first.
    pub(crate) fn speech_ready(&self) -> bool {
        self.speech.is_ready()
    }

    /// Transcribes voice note `message_id`, its sound in `file`,
    /// downloading the speech model first if need be.
    pub(crate) fn transcribe(&mut self, message_id: String, file: PathBuf, cx: &mut Context<Self>) {
        let ready = self.speech.is_ready();
        self.set_transcript(
            &message_id,
            if ready {
                Transcript::Working
            } else {
                Transcript::Fetching
            },
            cx,
        );
        let speech = self.speech.clone();
        let language = self.speech_language().code();
        let heard = cx.background_spawn(async move {
            speech.download().map_err(|error| error.to_string())?;
            let samples = natizap_playback::sound_samples(&file, SAMPLE_RATE)
                .map_err(|error| error.to_string())?;
            speech
                .transcribe(&samples, language)
                .map_err(|error| error.to_string())
        });
        cx.spawn(async move |this, cx| {
            let heard = heard.await;
            let _ = this.update(cx, |log, cx| match heard {
                Ok(text) => {
                    log.send_input(Input::Aside(Aside::Transcript(
                        message_id.clone(),
                        text.clone(),
                    )));
                    log.set_transcript(&message_id, Transcript::Done(text), cx);
                }
                Err(error) => {
                    tracing::warn!(%error, "voice note not transcribed");
                    log.set_transcript(&message_id, Transcript::Failed, cx);
                }
            });
        })
        .detach();
    }

    /// What was said in `heard`, dictated: written down by the speech
    /// model, downloading it first if need be. `None` when nothing could
    /// be made out.
    pub(crate) fn write_down(&self, heard: Heard, cx: &mut Context<Self>) -> Task<Option<String>> {
        let speech = self.speech.clone();
        let language = self.speech_language().code();
        cx.background_spawn(async move {
            let written = speech
                .download()
                .and_then(|()| speech.transcribe(&heard.samples_at(SAMPLE_RATE), language));
            match written {
                // Silence comes back as a note in brackets, "[BLANK_AUDIO]".
                Ok(text) if text.is_empty() || text.starts_with('[') => None,
                Ok(text) => Some(text),
                Err(error) => {
                    tracing::warn!(%error, "dictation not written down");
                    None
                }
            }
        })
    }

    fn set_transcript(&mut self, message_id: &str, transcript: Transcript, cx: &mut Context<Self>) {
        Arc::make_mut(&mut self.transcripts).insert(message_id.to_owned(), transcript);
        cx.notify();
    }
}
