//! Dictating into the composer: the waveform button listens, a second
//! click has the speech model write down what was said, on this computer,
//! and the words land at the caret to be read over before sending.

use gpui::prelude::*;
use gpui::{App, Context, Div, Focusable as _, Task, Window, div, px, rgb};
use natizap_playback::Recorder;
use natizap_speech::MODEL_MEGABYTES;
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{AlertDialog, Button, ButtonSize, ButtonVariant, Icon, Tr as _, fill};

use super::ConversationView;

/// Dictation into the composer, while under way.
#[derive(Debug, Default)]
pub(super) struct Dictation {
    now: Option<Dictating>,
    /// Asking before the speech model's first download.
    asking: bool,
}

#[derive(Debug)]
enum Dictating {
    Listening(Recorder),
    /// The speech model is writing it down; `fetching` while it is
    /// downloaded first.
    Writing {
        fetching: bool,
        _task: Task<()>,
    },
}

impl ConversationView {
    /// The button that starts dictating, and writes it down when clicked
    /// again.
    pub(super) fn dictate_button(&self, cx: &mut Context<Self>) -> Button {
        let (listening, tip) = match &self.dictation.now {
            None => (false, "Dictate"),
            Some(Dictating::Listening(_)) => (true, "Write down what you said"),
            Some(Dictating::Writing { .. }) => (false, "Writing down what you said…"),
        };
        Button::new("dictate")
            .icon(Icon::Waveform)
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Large)
            .round()
            .selected(listening)
            .tooltip(cx.tr(tip))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_dictation(window, cx)))
    }

    fn toggle_dictation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.dictation.now.take() {
            None if self.log.read(cx).speech_ready() => self.listen(cx),
            None => self.dictation.asking = true,
            Some(Dictating::Listening(recorder)) => {
                let ready = self.log.read(cx).speech_ready();
                let written = self
                    .log
                    .update(cx, |log, cx| log.write_down(recorder.stop(), cx));
                let task = cx.spawn_in(window, async move |this, cx| {
                    let written = written.await;
                    let _ = this.update_in(cx, |this, window, cx| {
                        this.dictation.now = None;
                        if let Some(text) = written {
                            this.type_dictated(&text, window, cx);
                        }
                        cx.notify();
                    });
                });
                self.dictation.now = Some(Dictating::Writing {
                    fetching: !ready,
                    _task: task,
                });
            }
            writing @ Some(Dictating::Writing { .. }) => self.dictation.now = writing,
        }
        cx.notify();
    }

    fn listen(&mut self, cx: &mut Context<Self>) {
        match Recorder::start() {
            Ok(recorder) => self.dictation.now = Some(Dictating::Listening(recorder)),
            Err(error) => self.mic_failed(&error, cx),
        }
        cx.notify();
    }

    /// Types `text` at the caret, a space apart from a word before it.
    fn type_dictated(&self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.composer.update(cx, |composer, cx| {
            let before = composer.text()[..composer.cursor()].chars().next_back();
            let spaced = if before.is_some_and(|c| !c.is_whitespace()) {
                format!(" {text}")
            } else {
                text.to_owned()
            };
            composer.insert(&spaced, window, cx);
        });
        window.focus(&self.composer.focus_handle(cx), cx);
    }

    /// What dictation is doing, above the composer, while it does it.
    pub(super) fn dictation_bar(&self, cx: &mut Context<Self>) -> Option<Div> {
        let theme = *cx.theme();
        let (dot, text) = match self.dictation.now.as_ref()? {
            Dictating::Listening(_) => (
                Some(theme.alert),
                cx.tr("Listening… click the waveform again to write it down"),
            ),
            Dictating::Writing { fetching: true, .. } => {
                (None, cx.tr("Downloading the speech model…"))
            }
            Dictating::Writing { .. } => (None, cx.tr("Writing down what you said…")),
        };
        Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(13.0))
                .text_color(rgb(theme.muted))
                .children(dot.map(|dot| div().size(px(8.0)).rounded_full().bg(rgb(dot))))
                .child(text),
        )
    }

    /// The question asked before the speech model's first download.
    pub(super) fn dictate_dialog(&self, cx: &mut Context<Self>) -> Option<AlertDialog> {
        if !self.dictation.asking {
            return None;
        }
        let view = cx.weak_entity();
        let close = {
            let view = view.clone();
            move |_: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |view, cx| {
                    view.dictation.asking = false;
                    cx.notify();
                });
            }
        };
        Some(
            AlertDialog::new(cx.tr("Dictate on this computer?"), close.clone())
                .description(fill(
                    cx.tr(
                        "natizap downloads a {size} MB speech model once. What you say is then \
                         written down here: your voice never leaves your computer.",
                    ),
                    &[("size", &MODEL_MEGABYTES.to_string())],
                ))
                .action(cx.tr("Cancel"), ButtonVariant::Ghost, close)
                .action(cx.tr("Dictate"), ButtonVariant::Primary, move |_, cx| {
                    let _ = view.update(cx, |view, cx| {
                        view.dictation.asking = false;
                        view.listen(cx);
                    });
                }),
        )
    }
}
