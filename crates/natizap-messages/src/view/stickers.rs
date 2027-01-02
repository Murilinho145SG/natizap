//! Stickers in the conversation: the picker the app hands it, shown in the
//! composer's tray, and keeping the stickers people send among favorites.

use std::collections::HashSet;
use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{
    AnyElement, AnyView, Context, ObjectFit, SharedString, WeakEntity, Window, div, img, px, rgb,
    svg,
};
use natizap_protocol::{ContentKind, Sticker};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Button, ButtonVariant, Icon, Menu, Tr as _, dialog};
use natizap_ui::{PictureSize, pictures};

use super::ConversationView;
use crate::items::{Bubble, MediaView};
use crate::log::PictureReady;

/// Side of a sticker shown large.
const LARGE: f32 = 280.0;

/// The user asked to keep a sticker among favorites, or take it out.
#[derive(Debug, Clone)]
pub struct StickerFavoriteToggled {
    /// The sticker.
    pub sticker: Sticker,
    /// Where its file already is on disk, when it is.
    pub file: Option<PathBuf>,
    /// Whether it is to be a favorite.
    pub favorite: bool,
}

/// The user asked to keep a sticker in packs: the app asks which.
#[derive(Debug, Clone)]
pub struct StickerPackWanted {
    /// The sticker.
    pub sticker: Sticker,
    /// Where its file already is on disk, when it is.
    pub file: Option<PathBuf>,
}

/// The user asked to make a sticker of a photo: the app shows how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickerOfPhotoWanted {
    /// Where the photo is.
    pub picture: PathBuf,
}

/// The user asked to make a sticker of another one: the app shows how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickerEditWanted {
    /// Where its picture is.
    pub picture: PathBuf,
    /// Where its sound is, when it has one.
    pub sound: Option<PathBuf>,
}

/// A picture to make a sticker of, while it downloads.
#[derive(Debug)]
pub(super) struct Making {
    message_id: String,
    /// The sticker it is, unless it is a photo.
    edited: Option<MediaView>,
}

impl ConversationView {
    /// Makes a sticker of the photo or the sticker `media`, downloading it
    /// first if it is not here yet.
    pub(super) fn make_sticker_of(&mut self, media: &MediaView, cx: &mut Context<Self>) {
        let (fetch, file) = (media.fetch.clone(), media.file.clone());
        self.making_sticker = Some(Making {
            message_id: fetch.message_id.clone(),
            edited: Some(media.clone()).filter(|media| media.fetch.kind == ContentKind::Sticker),
        });
        self.log.update(cx, |log, cx| {
            log.picture_for_sticker(fetch, file.as_deref(), cx);
        });
    }

    /// Every pane hears of the picture; the one that asked passes it on.
    pub(super) fn picture_ready(&mut self, ready: &PictureReady, cx: &mut Context<Self>) {
        let asked = |making: &mut Making| making.message_id == ready.message_id;
        let Some(making) = self.making_sticker.take_if(asked) else {
            return;
        };
        let picture = ready.file.clone();
        match making.edited {
            Some(sticker) => self.edit_sticker(picture, &sticker, cx),
            None => cx.emit(StickerOfPhotoWanted { picture }),
        }
    }

    /// Passes the sticker `media`, whose picture is here, on to be edited,
    /// once its sound is here too.
    fn edit_sticker(&self, picture: PathBuf, media: &MediaView, cx: &mut Context<Self>) {
        let log = self.log.read(cx);
        let here = media.sound.as_ref().and_then(|sound| log.saved_file(sound));
        let missing = media.sound.clone().filter(|_| here.is_none());
        let Some(missing) = missing else {
            cx.emit(StickerEditWanted {
                picture,
                sound: here,
            });
            return;
        };
        let fetching = self.log.update(cx, |log, cx| log.fetch_sound(missing, cx));
        cx.spawn(async move |this, cx| {
            // WhatsApp may hold it no longer: the picture is still worth
            // editing.
            let sound = fetching
                .await
                .inspect_err(|error| tracing::warn!(%error, "could not download a sticker's sound"))
                .ok();
            let _ = this.update(cx, |_, cx| {
                cx.emit(StickerEditWanted { picture, sound });
            });
        })
        .detach();
    }

    /// The favorite stickers to pick from, shown in the composer's tray
    /// beside the emoji.
    pub fn set_sticker_picker(&mut self, picker: AnyView) {
        self.sticker_picker = Some(picker);
    }

    /// The hashes of the favorite stickers, to offer adding or removing.
    pub fn set_favorite_stickers(&mut self, hashes: HashSet<String>, cx: &mut Context<Self>) {
        self.favorite_stickers = hashes;
        cx.notify();
    }

    /// The sticker `media` is, and its file when it is on disk.
    fn sticker_of(&self, media: &MediaView, cx: &Context<Self>) -> (Sticker, Option<PathBuf>) {
        let sticker = Sticker {
            sound: media.sound.as_ref().map(|sound| sound.media.clone()),
            ..Sticker::of(media.fetch.media.clone())
        };
        (sticker, self.sticker_file(media, cx))
    }

    fn sticker_file(&self, media: &MediaView, cx: &Context<Self>) -> Option<PathBuf> {
        media
            .file
            .clone()
            .filter(|file| file.exists())
            .or_else(|| self.log.read(cx).saved_file(&media.fetch))
    }

    /// Asks which packs keep the sticker `media`.
    fn want_packs(&mut self, media: &MediaView, cx: &mut Context<Self>) {
        let (sticker, file) = self.sticker_of(media, cx);
        cx.emit(StickerPackWanted { sticker, file });
    }

    /// Keeps the sticker `media` among favorites, or takes it out: shown at
    /// once, kept by the app.
    fn toggle_favorite(&mut self, media: &MediaView, cx: &mut Context<Self>) {
        let (sticker, file) = self.sticker_of(media, cx);
        let toggled = StickerFavoriteToggled {
            sticker,
            file,
            favorite: !self.is_favorite(media),
        };
        if toggled.favorite {
            self.favorite_stickers.insert(toggled.sticker.hash.clone());
        } else {
            self.favorite_stickers.remove(&toggled.sticker.hash);
        }
        cx.emit(toggled);
        cx.notify();
    }

    /// A sticker shown large, as a tap shows it on the phone, with the
    /// button keeping it among favorites. One still downloading shows
    /// where it will be.
    pub(super) fn sticker_viewer(
        &self,
        media: &MediaView,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let shown = large(media, self.sticker_file(media, cx), theme);
        let favorite = self.is_favorite(media);
        let (toggling, closing) = (cx.weak_entity(), cx.weak_entity());
        let (packing, packed) = (cx.weak_entity(), media.clone());
        let (editing, edited) = (cx.weak_entity(), media.clone());
        let media = media.clone();
        dialog(
            window,
            div()
                .id("sticker-large")
                .occlude()
                .flex()
                .flex_col()
                .items_center()
                .gap_4()
                .child(shown)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .gap_2()
                        .child(
                            Button::new("sticker-favorite")
                                .icon(Icon::Sticker)
                                .label(cx.tr(if favorite {
                                    "Remove from favorites"
                                } else {
                                    "Add to favorites"
                                }))
                                .variant(ButtonVariant::Secondary)
                                .on_click(move |_, _, cx| {
                                    let _ = toggling
                                        .update(cx, |view, cx| view.toggle_favorite(&media, cx));
                                }),
                        )
                        .child(
                            Button::new("sticker-packs")
                                .icon(Icon::Plus)
                                .label(cx.tr("Keep in packs"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(move |_, _, cx| {
                                    let _ = packing.update(cx, |view, cx| {
                                        view.close_sticker();
                                        view.want_packs(&packed, cx);
                                        cx.notify();
                                    });
                                }),
                        )
                        .when(editable(&edited), |actions| {
                            actions.child(
                                Button::new("sticker-edit")
                                    .icon(Icon::Edit)
                                    .label(cx.tr("Edit sticker"))
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(move |_, _, cx| {
                                        let _ = editing.update(cx, |view, cx| {
                                            view.close_sticker();
                                            view.make_sticker_of(&edited, cx);
                                            cx.notify();
                                        });
                                    }),
                            )
                        }),
                ),
            move |_, cx| {
                let _ = closing.update(cx, |view, cx| {
                    view.close_sticker();
                    cx.notify();
                });
            },
            theme,
        )
        .into_any_element()
    }

    /// Whether `media`, a sticker, is among the favorites.
    fn is_favorite(&self, media: &MediaView) -> bool {
        self.favorite_stickers
            .contains(&Sticker::of(media.fetch.media.clone()).hash)
    }

    /// The menu entry keeping a sticker among favorites or taking it out,
    /// for a bubble carrying one.
    pub(super) fn with_favorite_sticker(
        &self,
        menu: Menu,
        bubble: &Bubble,
        cx: &mut Context<Self>,
    ) -> Menu {
        let Some(media) = bubble
            .media
            .clone()
            .filter(|media| media.fetch.kind == ContentKind::Sticker)
        else {
            return menu;
        };
        let favorite = self.is_favorite(&media);
        let view: WeakEntity<Self> = cx.weak_entity();
        let (packing, packed) = (view.clone(), media.clone());
        let (editing, edited) = (view.clone(), media.clone());
        let menu = menu
            .action(
                Icon::Sticker,
                cx.tr(if favorite {
                    "Remove from favorites"
                } else {
                    "Add to favorites"
                }),
                move |_, cx| {
                    let _ = view.update(cx, |view, cx| {
                        view.close_message_popup(cx);
                        view.toggle_favorite(&media, cx);
                    });
                },
            )
            .action(Icon::Plus, cx.tr("Keep in packs"), move |_, cx| {
                let _ = packing.update(cx, |view, cx| {
                    view.close_message_popup(cx);
                    view.want_packs(&packed, cx);
                });
            });
        if !editable(&edited) {
            return menu;
        }
        menu.action(Icon::Edit, cx.tr("Edit sticker"), move |_, cx| {
            let _ = editing.update(cx, |view, cx| {
                view.close_message_popup(cx);
                view.make_sticker_of(&edited, cx);
            });
        })
    }
}

/// The sticker `media`, large, from `file`, or the mark of one still
/// downloading.
fn large(media: &MediaView, file: Option<PathBuf>, theme: Theme) -> AnyElement {
    match file {
        // Named, so an animated sticker plays.
        Some(file) => pictures(PictureSize::Sticker)
            .size(px(LARGE))
            .child(
                img(file)
                    .id(SharedString::from(format!(
                        "large-{}",
                        media.fetch.message_id
                    )))
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element(),
        None => div()
            .size(px(LARGE))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path(Icon::Download.path())
                    .size(px(32.0))
                    .text_color(rgb(theme.muted)),
            )
            .into_any_element(),
    }
}

/// Whether the sticker `media` can be made into another: a Lottie animation
/// is a drawing of shapes, not pictures to write on.
fn editable(media: &MediaView) -> bool {
    !media.fetch.media.is_lottie()
}
