//! Messages translated on this computer: the translation models are
//! downloaded once, when the user agrees, and stay loaded a while after
//! each translation, so the next one is quick, then let go: they weigh
//! over half a gigabyte in memory.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gpui::{AppContext as _, Context, Task};
use natizap_translate::{Tongue, TranslationModels, Translator};

use super::MessageLog;

/// How long the models stay loaded after a translation.
const KEPT_LOADED: Duration = Duration::from_mins(5);

/// Where a message's translation stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Translation {
    /// The models are downloading, for this message.
    Fetching,
    Working,
    Done {
        /// The language it was in, named in that language.
        from: Option<String>,
        text: String,
    },
    /// It is in the interface's language already.
    Same,
    Failed,
}

/// The translation models and the translator, while loaded.
pub(super) struct Translating {
    models: TranslationModels,
    loaded: Arc<Mutex<Option<Translator>>>,
    shown: Arc<HashMap<String, Translation>>,
    letting_go: Task<()>,
}

impl std::fmt::Debug for Translating {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Translating").finish_non_exhaustive()
    }
}

impl Translating {
    /// Translation with the models kept in `models_dir`.
    pub(super) fn new(models_dir: &Path) -> Self {
        Self {
            models: TranslationModels::in_dir(&models_dir.join("translation")),
            loaded: Arc::default(),
            shown: Arc::default(),
            letting_go: Task::ready(()),
        }
    }
}

impl MessageLog {
    /// The translations shown, by message id.
    pub(crate) fn translations(&self) -> &Arc<HashMap<String, Translation>> {
        &self.translating.shown
    }

    /// How much translating into `into` downloads first; nothing once the
    /// models are there.
    pub(crate) fn translation_megabytes(&self, into: Tongue) -> u32 {
        self.translating.models.megabytes(into)
    }

    /// Translates message `message_id`, saying `text`, into `into`,
    /// downloading the models first if need be.
    pub(crate) fn translate(
        &mut self,
        message_id: String,
        text: String,
        into: Tongue,
        cx: &mut Context<Self>,
    ) {
        let models = self.translating.models.clone();
        let state = if models.is_ready(into) {
            Translation::Working
        } else {
            Translation::Fetching
        };
        self.show_translation(&message_id, Some(state), cx);
        let loaded = Arc::clone(&self.translating.loaded);
        let working = cx.background_spawn(async move {
            let mut loaded = loaded.lock().unwrap_or_else(PoisonError::into_inner);
            if loaded
                .as_ref()
                .is_none_or(|translator| translator.into() != into)
            {
                *loaded = None;
                models.download(into)?;
                *loaded = Some(models.load(into)?);
            }
            match loaded.as_mut() {
                Some(translator) => translator.translate(&text),
                None => Ok(None),
            }
        });
        cx.spawn(async move |this, cx| {
            let translated = working.await;
            let _ = this.update(cx, |log, cx| {
                let state = match translated {
                    Ok(Some(translated)) => Translation::Done {
                        from: translated.from,
                        text: translated.text,
                    },
                    Ok(None) => Translation::Same,
                    Err(error) => {
                        tracing::warn!(%error, "message not translated");
                        Translation::Failed
                    }
                };
                log.show_translation(&message_id, Some(state), cx);
                log.let_go_later(cx);
            });
        })
        .detach();
    }

    /// Shows message `message_id` as written again.
    pub(crate) fn show_original(&mut self, message_id: &str, cx: &mut Context<Self>) {
        self.show_translation(message_id, None, cx);
    }

    fn show_translation(
        &mut self,
        message_id: &str,
        state: Option<Translation>,
        cx: &mut Context<Self>,
    ) {
        let shown = Arc::make_mut(&mut self.translating.shown);
        match state {
            Some(state) => shown.insert(message_id.to_owned(), state),
            None => shown.remove(message_id),
        };
        cx.notify();
    }

    /// Lets the models go a while from now, unless another translation
    /// comes first.
    fn let_go_later(&mut self, cx: &mut Context<Self>) {
        let loaded = Arc::clone(&self.translating.loaded);
        let timer = cx.background_executor().timer(KEPT_LOADED);
        self.translating.letting_go = cx.background_spawn(async move {
            timer.await;
            *loaded.lock().unwrap_or_else(PoisonError::into_inner) = None;
        });
    }
}
