//! The chat settings' section of the settings window: how the conversation
//! shows who is typing, the quick replies, and what draws behind the
//! messages.

use gpui::prelude::*;
use gpui::{Context, Div, Entity, FontWeight, SharedString, Window, div, px, rgb};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Button, ButtonVariant, Icon, Switch, TextInput};

use crate::log::{Backdrop, MessageLog, SpeechLanguage, TypingLook};

/// Shows and changes how `log`'s conversation shows who is typing.
pub struct ChatSettings {
    log: Entity<MessageLog>,
    /// The word of the quick reply being added.
    word: Entity<TextInput>,
    /// Its text.
    text: Entity<TextInput>,
}

impl std::fmt::Debug for ChatSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatSettings").finish_non_exhaustive()
    }
}

impl ChatSettings {
    /// Shows `log`'s chat settings.
    pub fn new(log: Entity<MessageLog>, cx: &mut Context<Self>) -> Self {
        cx.observe(&log, |_, _, cx| cx.notify()).detach();
        let word = cx.new(|cx| TextInput::new("word", cx));
        let text = cx.new(|cx| TextInput::new("What it sends", cx));
        Self { log, word, text }
    }

    /// Buttons choosing the language voice notes are transcribed in.
    fn speech_languages(&self, cx: &mut Context<Self>) -> Div {
        let chosen = self.log.read(cx).speech_language();
        div()
            .flex()
            .gap_1()
            .children(SpeechLanguage::ALL.into_iter().map(|language| {
                let log = self.log.clone();
                Button::new(SharedString::from(format!("speech-{}", language.label())))
                    .label(language.label())
                    .variant(ButtonVariant::Ghost)
                    .selected(language == chosen)
                    .on_click(move |_, _, cx| {
                        log.update(cx, |log, cx| log.set_speech_language(language, cx));
                    })
            }))
    }

    /// Saves the quick reply typed in, and empties the fields.
    fn add_quick_reply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let word = self.word.read(cx).text().to_owned();
        let text = self.text.read(cx).text().trim().to_owned();
        if word.trim().is_empty() || text.is_empty() {
            return;
        }
        self.log
            .update(cx, |log, cx| log.set_quick_reply(&word, Some(text), cx));
        self.word.update(cx, |field, cx| field.clear(window, cx));
        self.text.update(cx, |field, cx| field.clear(window, cx));
    }

    /// The saved quick replies, each with a way to delete it, then fields
    /// to add one.
    fn quick_replies(&self, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let replies = self.log.read(cx).quick_replies().to_vec();
        let field = |input: &Entity<TextInput>| {
            div()
                .px_3()
                .py_1p5()
                .rounded_lg()
                .bg(rgb(theme.raised))
                .text_size(px(13.5))
                .child(input.clone())
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .px_5()
            .py_2()
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .child("Type / and the word in a chat to send its text."),
            )
            .children(replies.into_iter().map(|reply| {
                let (log, word) = (self.log.clone(), reply.word.clone());
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_size(px(13.5))
                    .child(
                        div()
                            .flex_none()
                            .text_color(rgb(theme.accent))
                            .child(format!("/{}", reply.word)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(rgb(theme.muted))
                            .child(reply.text),
                    )
                    .child(
                        Button::new(SharedString::from(format!("forget-{word}")))
                            .icon(Icon::Trash)
                            .variant(ButtonVariant::Ghost)
                            .round()
                            .tooltip("Delete")
                            .on_click(move |_, _, cx| {
                                log.update(cx, |log, cx| log.set_quick_reply(&word, None, cx));
                            }),
                    )
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(110.0)).flex_none().child(field(&self.word)))
                    .child(div().flex_1().min_w_0().child(field(&self.text)))
                    .child(
                        Button::new("add-quick-reply")
                            .label("Add")
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.add_quick_reply(window, cx);
                            })),
                    ),
            )
    }
}

impl Render for ChatSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let names = self.log.read(cx).typing_look() == TypingLook::NamesAndFaces;
        let dots = self.log.read(cx).backdrop() == Backdrop::Dots;
        let undo = self.log.read(cx).undo_send();
        let (typing, backdrop, holding) = (self.log.clone(), self.log.clone(), self.log.clone());
        div()
            .flex()
            .flex_col()
            .child(heading("Typing", theme))
            .child(setting(
                "Names while typing",
                "Say who is typing beside their pictures",
                Switch::new("typing-names", names).on_toggle(move |on, _, cx| {
                    let look = if on {
                        TypingLook::NamesAndFaces
                    } else {
                        TypingLook::FacesOnly
                    };
                    typing.update(cx, |log, cx| log.set_typing_look(look, cx));
                }),
                theme,
            ))
            .child(heading("Sending", theme))
            .child(setting(
                "Undo send",
                "Wait 5 seconds before a message goes, to take it back",
                Switch::new("undo-send", undo).on_toggle(move |on, _, cx| {
                    holding.update(cx, |log, cx| log.set_undo_send(on, cx));
                }),
                theme,
            ))
            .child(heading("Voice notes", theme))
            .child(setting(
                "Language",
                "Auto can miss on short notes",
                self.speech_languages(cx),
                theme,
            ))
            .child(heading("Quick replies", theme))
            .child(self.quick_replies(cx))
            .child(heading("Background", theme))
            .child(setting(
                "Dotted background",
                "A faint grid of dots behind the messages",
                Switch::new("backdrop-dots", dots).on_toggle(move |on, _, cx| {
                    let look = if on { Backdrop::Dots } else { Backdrop::Plain };
                    backdrop.update(cx, |log, cx| log.set_backdrop(look, cx));
                }),
                theme,
            ))
    }
}

fn heading(title: &'static str, theme: Theme) -> Div {
    div()
        .px_5()
        .pt_3()
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme.muted))
        .child(title)
}

/// One setting's row: what it is, a line on what it does, and `control`.
fn setting(
    title: &'static str,
    detail: &'static str,
    control: impl IntoElement,
    theme: Theme,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_5()
        .py_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(title)
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(rgb(theme.muted))
                        .child(detail),
                ),
        )
        .child(control)
}
