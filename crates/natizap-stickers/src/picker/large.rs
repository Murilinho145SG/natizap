//! A sticker shown large before it is sent, with its sound and what else
//! can be done with it.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Task, Window, div, px};
use natizap_playback::{SOUND_RATE, sound_samples};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Button, ButtonVariant, Icon, Tr as _, dialog};

use super::{Over, StickerPicked, StickerPicker, picture};
use crate::maker::StickerMakerWanted;
use crate::playing::Playing;
use crate::shelf::KeptSticker;

/// Side of a sticker shown large.
const LARGE: f32 = 280.0;

impl StickerPicker {
    /// Shows `kept` large, playing its sound, as a click on it in a chat
    /// does.
    pub(super) fn preview(
        &mut self,
        kept: KeptSticker,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(sound) = kept.sound_file.clone() {
            self.play(sound, cx);
        }
        self.show_over(Over::Sticker(Box::new(kept)), window, cx);
    }

    fn play(&mut self, sound: PathBuf, cx: &mut Context<Self>) {
        let samples: Task<_> = cx.background_spawn(async move {
            sound_samples(&sound, SOUND_RATE)
                .inspect_err(|error| tracing::warn!(%error, "could not read a sticker's sound"))
                .ok()
        });
        self.playing = Some(Playing::start(
            samples,
            |picker: &mut Self| &mut picker.playing,
            cx,
        ));
        cx.notify();
    }

    /// A sticker shown large, to see it before it is sent, with what else
    /// can be done with it.
    pub(super) fn large(
        &self,
        kept: &KeptSticker,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let hash = &kept.sticker.hash;
        let favorite = self
            .shelf
            .read(cx)
            .favorites()
            .any(|known| known.sticker.hash == *hash);
        let (sending, starring, packing) =
            (kept.clone(), kept.sticker.clone(), kept.sticker.clone());
        let actions = div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap_2()
            .children(self.hear_button(kept, cx))
            .when(kept.sendable(), |actions| {
                actions.child(
                    Button::new("sticker-send")
                        .icon(Icon::Send)
                        .label(cx.tr("Send"))
                        .variant(ButtonVariant::Primary)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.emit(StickerPicked(sending.clone()));
                            this.close_over(window, cx);
                        })),
                )
            })
            .child(
                Button::new("sticker-star")
                    .icon(Icon::Star)
                    .label(cx.tr(if favorite {
                        "Remove from favorites"
                    } else {
                        "Add to favorites"
                    }))
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let sticker = starring.clone();
                        this.shelf.update(cx, |shelf, cx| {
                            shelf.set_favorite(sticker, None, !favorite, cx);
                        });
                    })),
            )
            .child(
                Button::new("sticker-pack")
                    .icon(Icon::Plus)
                    .label(cx.tr("Keep in packs"))
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.choose_packs(packing.clone(), window, cx);
                    })),
            )
            .children(Self::edit_button(kept, cx));
        let content = div()
            .id("sticker-preview")
            .occlude()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .child(
                div()
                    .size(px(LARGE))
                    .child(picture(kept, "large", 48.0, cx)),
            )
            .child(actions);
        let picker = cx.weak_entity();
        dialog(
            window,
            content,
            move |window, cx| {
                let _ = picker.update(cx, |picker, cx| picker.close_over(window, cx));
            },
            theme,
        )
        .into_any_element()
    }

    /// Hears the sound of `kept`, or stops it, when it has one.
    fn hear_button(&self, kept: &KeptSticker, cx: &mut Context<Self>) -> Option<Button> {
        let sound = kept.sound_file.clone()?;
        let playing = self.playing.is_some();
        let button = Button::new("sticker-hear")
            .icon(if playing { Icon::Pause } else { Icon::Play })
            .variant(ButtonVariant::Secondary)
            .round()
            .tooltip(cx.tr(if playing { "Stop" } else { "Play" }))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.playing.take().is_none() {
                    this.play(sound.clone(), cx);
                }
                cx.notify();
            }));
        Some(button)
    }

    /// Makes another sticker of `kept`; none of a Lottie animation, which
    /// is a drawing of shapes, not pictures to write on.
    fn edit_button(kept: &KeptSticker, cx: &mut Context<Self>) -> Option<Button> {
        let wanted = StickerMakerWanted::Sticker {
            picture: kept.file.clone().filter(|_| !kept.sticker.lottie)?,
            sound: kept.sound_file.clone(),
        };
        let button = Button::new("sticker-edit")
            .icon(Icon::Edit)
            .label(cx.tr("Edit sticker"))
            .variant(ButtonVariant::Secondary)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.close_over(window, cx);
                cx.emit(wanted.clone());
            }));
        Some(button)
    }
}
