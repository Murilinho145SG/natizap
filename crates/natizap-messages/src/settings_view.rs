//! The chat settings' section of the settings window: how the conversation
//! shows who is typing, the quick replies, and what draws behind the
//! messages.

use gpui::prelude::*;
use std::path::Path;

use gpui::{Context, Div, Entity, PathPromptOptions, SharedString, Window, div, px, rgb};
use natizap_ocr::MODELS_MEGABYTES;
use natizap_ui::Tr as _;
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Button, ButtonVariant, Icon, Switch, TextInput, fill, section_title};

use crate::log::{AutoDownload, Backdrop, MessageLog, PhotoReading, SpeechLanguage, TypingLook};
use crate::store::Keeping;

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
    /// Reading photos, so a search finds them by their words, and how far
    /// along it is.
    fn photo_text(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let log = self.log.read(cx);
        let (on, reading) = (log.reads_photos(), log.photo_reading());
        let detail: SharedString = match reading {
            PhotoReading::Off => fill(
                cx.tr("Read the words in photos on this computer, after a {size} MB download"),
                &[("size", &MODELS_MEGABYTES.to_string())],
            )
            .into(),
            PhotoReading::Fetching => cx.tr("Downloading the reading models…").into(),
            PhotoReading::Reading(left) => fill(
                cx.tr("{count} photos left to read"),
                &[("count", &left.to_string())],
            )
            .into(),
            PhotoReading::Done => cx.tr("Every downloaded photo is read").into(),
            PhotoReading::Failed => cx.tr("The reading models could not be downloaded").into(),
        };
        let reader = self.log.clone();
        setting(
            cx.tr("Find photos by their text"),
            detail,
            Switch::new("photo-text", on).on_toggle(move |on, _, cx| {
                reader.update(cx, |log, cx| log.set_reads_photos(on, cx));
            }),
            theme,
        )
    }

    /// A switch for each kind of media downloaded as soon as it shows.
    fn auto_download(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let taken = self.log.read(cx).auto_download();
        div()
            .flex()
            .flex_col()
            .child(self.auto_switch(
                ("auto-photos", "Photos", "Photos in chats"),
                taken.photos,
                |taken, on| taken.photos = on,
                theme,
                cx,
            ))
            .child(self.auto_switch(
                ("auto-stickers", "Stickers", "Stickers in chats"),
                taken.stickers,
                |taken, on| taken.stickers = on,
                theme,
                cx,
            ))
            .child(self.auto_switch(
                (
                    "auto-videos",
                    "GIFs and short videos",
                    "GIFs, video notes and short videos",
                ),
                taken.videos,
                |taken, on| taken.videos = on,
                theme,
                cx,
            ))
    }

    /// The row of one kind of media: its switch's `id`, `title` and
    /// `detail`, whether it is `on`, and how turning it changes the set.
    fn auto_switch(
        &self,
        (id, title, detail): (&'static str, &'static str, &'static str),
        on: bool,
        turn: fn(&mut AutoDownload, bool),
        theme: Theme,
        cx: &Context<Self>,
    ) -> Div {
        let log = self.log.clone();
        setting(
            cx.tr(title),
            cx.tr(detail),
            Switch::new(id, on).on_toggle(move |on, _, cx| {
                log.update(cx, |log, cx| {
                    let mut taken = log.auto_download();
                    turn(&mut taken, on);
                    log.set_auto_download(taken, cx);
                });
            }),
            theme,
        )
    }

    /// Whether messages stay readable after their senders delete or edit
    /// them.
    fn keeping(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let kept = self.log.read(cx).keeping();
        let (deleting, editing) = (self.log.clone(), self.log.clone());
        div()
            .flex()
            .flex_col()
            .child(setting(
                cx.tr("Keep deleted messages"),
                cx.tr("What others delete for everyone stays readable here, marked as deleted"),
                Switch::new("keep-deleted", kept.deleted).on_toggle(move |deleted, _, cx| {
                    deleting.update(cx, |log, cx| {
                        let kept = log.keeping();
                        log.set_keeping(Keeping { deleted, ..kept }, cx);
                    });
                }),
                theme,
            ))
            .child(setting(
                cx.tr("Keep earlier versions"),
                cx.tr("What edited messages said before, in their menu"),
                Switch::new("keep-edits", kept.edits).on_toggle(move |edits, _, cx| {
                    editing.update(cx, |log, cx| {
                        let kept = log.keeping();
                        log.set_keeping(Keeping { edits, ..kept }, cx);
                    });
                }),
                theme,
            ))
            .child(
                div()
                    .px_5()
                    .pb_2()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .child(cx.tr(
                        "Only from when you turn these on, and only on this computer: your phone does not keep them.",
                    )),
            )
    }

    /// Asks for the folder downloads are copied into, then keeps it.
    fn choose_copies_folder(&mut self, cx: &mut Context<Self>) {
        let log = self.log.downgrade();
        let picking = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(cx.tr("Copy downloads here").into()),
        });
        cx.spawn(async move |_, cx| {
            let folder = match picking.await {
                Ok(Ok(Some(mut paths))) if !paths.is_empty() => paths.swap_remove(0),
                Ok(Ok(_)) | Err(_) => return,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "could not ask where to copy downloads");
                    return;
                }
            };
            let _ = log.update(cx, |log, cx| log.set_media_copies(Some(folder), cx));
        })
        .detach();
    }

    /// Where downloads are copied, one folder per chat, and the way to
    /// choose that folder or stop.
    fn media_copies(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let folder = self.log.read(cx).media_copies().map(Path::to_owned);
        let detail: SharedString = match &folder {
            Some(folder) => folder.display().to_string().into(),
            None => cx
                .tr("Every file downloaded from now on, in a folder for each chat")
                .into(),
        };
        let stop = folder.is_some().then(|| {
            let log = self.log.clone();
            Button::new("stop-copies")
                .label(cx.tr("Stop"))
                .variant(ButtonVariant::Ghost)
                .on_click(move |_, _, cx| {
                    log.update(cx, |log, cx| log.set_media_copies(None, cx));
                })
        });
        let choose = Button::new("choose-copies")
            .label(cx.tr("Choose folder…"))
            .variant(ButtonVariant::Secondary)
            .on_click(cx.listener(|this, _, _, cx| this.choose_copies_folder(cx)));
        setting(
            cx.tr("Keep a copy in a folder"),
            detail,
            div().flex().gap_2().children(stop).child(choose),
            theme,
        )
    }

    fn speech_languages(&self, cx: &mut Context<Self>) -> Div {
        let chosen = self.log.read(cx).speech_language();
        div()
            .flex()
            .gap_1()
            .children(SpeechLanguage::ALL.into_iter().map(|language| {
                let log = self.log.clone();
                Button::new(SharedString::from(format!("speech-{}", language.label())))
                    .label(cx.tr(language.label()))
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
                .rounded(theme.corner(8.0))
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
                    .child(cx.tr("Type / and the word in a chat to send its text.")),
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
                            .tooltip(cx.tr("Delete"))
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
                            .label(cx.tr("Add"))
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
        let spelling = self.log.read(cx).spell_check();
        let (typing, backdrop, holding) = (self.log.clone(), self.log.clone(), self.log.clone());
        let checking = self.log.clone();
        div()
            .flex()
            .flex_col()
            .child(heading(Icon::Edit, cx.tr("Typing"), theme))
            .child(setting(
                cx.tr("Names while typing"),
                cx.tr("Say who is typing beside their pictures"),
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
            .child(setting(
                cx.tr("Check spelling"),
                cx.tr("Underline misspelled words, in Portuguese and English"),
                Switch::new("spell-check", spelling).on_toggle(move |on, _, cx| {
                    checking.update(cx, |log, cx| log.set_spell_check(on, cx));
                }),
                theme,
            ))
            .child(heading(Icon::Send, cx.tr("Sending"), theme))
            .child(setting(
                cx.tr("Undo send"),
                cx.tr("Wait 5 seconds before a message goes, to take it back"),
                Switch::new("undo-send", undo).on_toggle(move |on, _, cx| {
                    holding.update(cx, |log, cx| log.set_undo_send(on, cx));
                }),
                theme,
            ))
            .child(heading(Icon::Download, cx.tr("Automatic download"), theme))
            .child(
                div()
                    .px_5()
                    .pt_1()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .child(cx.tr("What is off downloads when you click it.")),
            )
            .child(self.auto_download(theme, cx))
            .child(self.media_copies(theme, cx))
            .child(heading(
                Icon::Trash,
                cx.tr("Deleted and edited messages"),
                theme,
            ))
            .child(self.keeping(theme, cx))
            .child(heading(Icon::Mic, cx.tr("Voice notes"), theme))
            .child(setting(
                cx.tr("Language"),
                cx.tr("Auto can miss on short notes"),
                self.speech_languages(cx),
                theme,
            ))
            .child(heading(Icon::Search, cx.tr("Search"), theme))
            .child(self.photo_text(theme, cx))
            .child(heading(Icon::Reply, cx.tr("Quick replies"), theme))
            .child(self.quick_replies(cx))
            .child(heading(Icon::Grid, cx.tr("Background"), theme))
            .child(setting(
                cx.tr("Dotted background"),
                cx.tr("A faint grid of dots behind the messages"),
                Switch::new("backdrop-dots", dots).on_toggle(move |on, _, cx| {
                    let look = if on { Backdrop::Dots } else { Backdrop::Plain };
                    backdrop.update(cx, |log, cx| log.set_backdrop(look, cx));
                }),
                theme,
            ))
    }
}

fn heading(icon: Icon, title: &'static str, theme: Theme) -> Div {
    section_title(icon, title, theme).px_5().pt_3()
}

/// One setting's row: what it is, a line on what it does, and `control`.
fn setting(
    title: &'static str,
    detail: impl Into<SharedString>,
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
                        .child(detail.into()),
                ),
        )
        .child(control)
}
