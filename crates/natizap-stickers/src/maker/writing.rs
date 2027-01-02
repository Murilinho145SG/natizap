//! Writing on the sticker being made: the words chosen, the field they are
//! typed in, and their color, size and outline.

use gpui::prelude::*;
use gpui::{Context, Div, Focusable as _, Pixels, Point, Window, div, px, rgb};
use natizap_drawing::INKS;
use natizap_ui::theme::Theme;
use natizap_ui::{Button, ButtonSize, ButtonVariant, Icon, Slider, Tr as _, swatches};

use super::render::slider_row;
use super::{Dragged, PREVIEW, StickerMaker};
use crate::words::{LEAST_SIZE, MOST_SIZE, Words, under};

impl StickerMaker {
    /// Adds words, to be typed.
    fn add_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.words.push(Words::new(&self.words));
        self.write_on(self.words.len() - 1, window, cx);
    }

    /// Takes up the words at `index`, to change them.
    fn write_on(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(words) = self.words.get(index) else {
            return;
        };
        let text = words.text.clone();
        // Chosen only once the field holds them: it is heard as it changes.
        self.writing = None;
        self.field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.insert(&text, window, cx);
        });
        self.writing = Some(index);
        window.focus(&self.field.focus_handle(cx), cx);
        cx.notify();
    }

    /// Takes what was typed in the field.
    pub(super) fn typed(&mut self, cx: &mut Context<Self>) {
        let text = self.field.read(cx).text().to_owned();
        self.change_words(|words| words.text = text, cx);
    }

    fn change_words(&mut self, change: impl FnOnce(&mut Words), cx: &mut Context<Self>) {
        let Some(words) = self.writing.and_then(|index| self.words.get_mut(index)) else {
            return;
        };
        let before = words.clone();
        change(words);
        if *words != before {
            self.redraw(cx);
        }
        cx.notify();
    }

    /// Lets the words go as they are; those that say nothing go away.
    pub(super) fn stop_writing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.writing.take().is_none() {
            return;
        }
        let count = self.words.len();
        self.words.retain(|words| !words.text.trim().is_empty());
        if self.words.len() != count {
            self.redraw(cx);
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn remove_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.change_words(|words| words.text.clear(), cx);
        self.stop_writing(window, cx);
    }

    /// Takes hold of what is at `at`, a point of the preview: words, which
    /// it also takes up, or the picture.
    pub(super) fn press(
        &mut self,
        pointer: Point<Pixels>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = (f32::from(at.x) / PREVIEW, f32::from(at.y) / PREVIEW);
        let found = under(&self.covered, at).filter(|index| *index < self.words.len());
        let held = if let Some(index) = found {
            if self.writing != Some(index) {
                self.take_up(index, window, cx);
            }
            window.focus(&self.field.focus_handle(cx), cx);
            // From where they show: they were kept on the sticker.
            if let Some(covered) = self.covered[index] {
                self.change_words(|words| words.at = covered.at, cx);
            }
            Dragged::Words
        } else {
            self.stop_writing(window, cx);
            Dragged::Picture
        };
        self.dragging = Some((pointer, held));
    }

    /// Takes up the words at `index` in place of those being written.
    fn take_up(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        // Words that say nothing go away, moving those after them.
        let gone = self.words[..index]
            .iter()
            .filter(|words| words.text.trim().is_empty())
            .count();
        self.stop_writing(window, cx);
        self.write_on(index - gone, window, cx);
    }

    /// Moves the words taken up by `by`, in fractions of the sticker's
    /// sides.
    pub(super) fn drag_words(&mut self, by: (f32, f32), cx: &mut Context<Self>) {
        self.change_words(|words| words.drag(by), cx);
    }

    /// A frame around the words taken up, over the preview.
    pub(super) fn words_frame(&self, theme: Theme) -> Option<Div> {
        let covered = (*self.covered.get(self.writing?)?)?;
        let margin = px(4.0);
        Some(
            div()
                .absolute()
                .left(px(covered.left * PREVIEW) - margin)
                .top(px(covered.top * PREVIEW) - margin)
                .w(px((covered.right - covered.left) * PREVIEW) + margin * 2.0)
                .h(px((covered.bottom - covered.top) * PREVIEW) + margin * 2.0)
                .rounded(theme.corner(6.0))
                .border_1()
                .border_color(rgb(theme.accent)),
        )
    }

    /// The way to words, beside the sound's.
    pub(super) fn add_words_button(cx: &mut Context<Self>) -> Button {
        Button::new("sticker-words")
            .icon(Icon::Text)
            .label(cx.tr("Add text"))
            .size(ButtonSize::Small)
            .variant(ButtonVariant::Ghost)
            .on_click(cx.listener(|this, _, window, cx| this.add_words(window, cx)))
    }

    /// What the words taken up say and how they look; `None` while none
    /// are.
    pub(super) fn words_tools(&self, theme: Theme, cx: &mut Context<Self>) -> Option<Div> {
        let words = self.words.get(self.writing?)?;
        let (inking, sizing) = (cx.weak_entity(), cx.weak_entity());
        let inks = swatches(
            "sticker-ink",
            &INKS,
            words.ink,
            theme,
            move |index, window, cx| {
                let _ = inking.update(cx, |this, cx| {
                    this.change_words(|words| words.ink = index, cx);
                    window.focus(&this.field.focus_handle(cx), cx);
                });
            },
        );
        let size = (words.size - LEAST_SIZE) / (MOST_SIZE - LEAST_SIZE);
        let size = Slider::new("sticker-words-size", size).on_change(move |fraction, _, cx| {
            let _ = sizing.update(cx, |this, cx| {
                let size = LEAST_SIZE + fraction * (MOST_SIZE - LEAST_SIZE);
                this.change_words(|words| words.size = size, cx);
            });
        });
        let typed = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px_4()
                    .py_2()
                    .rounded(theme.corner(18.0))
                    .bg(rgb(theme.raised))
                    .child(self.field.clone()),
            )
            .child(
                Button::new("sticker-no-words")
                    .icon(Icon::Trash)
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr("Remove the text"))
                    .on_click(cx.listener(|this, _, window, cx| this.remove_words(window, cx))),
            );
        let looks = div()
            .flex()
            .items_center()
            .justify_between()
            .child(inks)
            .child(
                Button::new("sticker-outline")
                    .label(cx.tr("Outline"))
                    .size(ButtonSize::Small)
                    .variant(if words.outlined {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.change_words(|words| words.outlined = !words.outlined, cx);
                        window.focus(&this.field.focus_handle(cx), cx);
                    })),
            );
        Some(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(typed)
                .child(looks)
                .child(slider_row(cx.tr("Text size").into(), size, theme)),
        )
    }
}
