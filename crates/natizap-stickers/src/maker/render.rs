//! How the sticker maker is drawn: the sticker, the shapes and zoom under
//! it, its sound, and what to do with it.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, Context, Div, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit, Point,
    SharedString, Window, canvas, div, img, px, rgb,
};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{
    Button, ButtonSize, ButtonVariant, Icon, PictureSize, Slider, Tr as _, dialog, fill, pictures,
};

use super::{LONGEST_SOUND, PREVIEW, StickerMaker, StickerMakerClosed, Then};
use crate::making::{Cut, Framing, MOST_ZOOM};
use crate::packing::{heading, panel};

impl Render for StickerMaker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for image in self.retired.drain(..) {
            if let Err(error) = window.drop_image(image) {
                tracing::debug!(%error, "could not free a sticker's drawing");
            }
        }
        if let Some(chooser) = &self.choosing {
            return chooser.clone().into_any_element();
        }
        let theme = *cx.theme();
        let made = self.source.is_some();
        let panel = panel("sticker-maker", theme)
            .w(px(440.0))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    if this.writing.is_some() {
                        this.stop_writing(window, cx);
                    } else {
                        cx.emit(StickerMakerClosed);
                    }
                }
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    this.drag(event.position, cx);
                } else {
                    this.dragging = None;
                }
            }))
            .child(heading(cx.tr(if self.edits {
                "Edit sticker"
            } else {
                "Create sticker"
            })))
            .child(div().flex().justify_center().child(self.preview(theme, cx)))
            .when(made, |panel| match self.words_tools(theme, cx) {
                // In place of the rest, which would not all fit under it in
                // a small window.
                Some(tools) => panel.child(tools),
                None => panel
                    .child(self.framing_tools(theme, cx))
                    .child(self.sound_tools(theme, cx)),
            })
            .children(self.error.map(|error| {
                div()
                    .text_size(px(13.0))
                    .text_color(rgb(theme.alert))
                    .child(cx.tr(error))
            }))
            .child(self.actions(cx));
        let maker = cx.weak_entity();
        let close = move |_: &mut Window, cx: &mut App| {
            let _ = maker.update(cx, |_, cx| cx.emit(StickerMakerClosed));
        };
        dialog(window, panel, close, theme).into_any_element()
    }
}

impl StickerMaker {
    /// The sticker as it is framed, dragged to move the picture in it, or
    /// the way to choose one.
    fn preview(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let frame = div()
            .size(px(PREVIEW))
            .flex()
            .items_center()
            .justify_center();
        let Some(drawn) = self.drawn.clone() else {
            return frame
                .rounded(theme.corner(12.0))
                .bg(rgb(theme.raised))
                .when(self.busy == 0 && self.source.is_none(), |frame| {
                    frame.child(
                        Button::new("sticker-picture")
                            .icon(Icon::Plus)
                            .label(cx.tr("Choose a photo"))
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|_, _, _, cx| {
                                Self::pick(cx, Self::read_picture);
                            })),
                    )
                });
        };
        // Where the sticker is in the window, to tell what a press is on.
        let placed = Rc::new(Cell::new(Point::default()));
        let placing = Rc::clone(&placed);
        frame.child(
            div()
                .id("sticker-frame")
                .relative()
                .size_full()
                .cursor_grab()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        // The dialog would take the keyboard from the words.
                        window.prevent_default();
                        let at = event.position - placed.get();
                        this.press(event.position, at, window, cx);
                    }),
                )
                .child(
                    canvas(
                        move |bounds, _, _| placing.set(bounds.origin),
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .child(
                    pictures(PictureSize::Sticker).size_full().child(
                        img(drawn)
                            .id("sticker-drawn")
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    ),
                )
                .children(self.words_frame(theme)),
        )
    }

    /// The shapes to cut the picture to, how close it is, and another one.
    fn framing_tools(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let shapes = [
            ("sticker-whole", Cut::Whole, "Whole photo"),
            ("sticker-rounded", Cut::Rounded, "Square"),
            ("sticker-circle", Cut::Circle, "Circle"),
        ]
        .map(|(id, cut, label)| {
            Button::new(id)
                .label(cx.tr(label))
                .size(ButtonSize::Small)
                .variant(if self.framing.cut == cut {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Ghost
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    let framing = Framing {
                        cut,
                        ..this.framing
                    };
                    this.reframe(framing, cx);
                }))
        });
        let zoom = cx.weak_entity();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .children(shapes)
                    .child(div().flex_1())
                    .child(
                        Button::new("sticker-other-picture")
                            .label(cx.tr("Another photo"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(|_, _, _, cx| {
                                Self::pick(cx, Self::read_picture);
                            })),
                    ),
            )
            .child(slider_row(
                cx.tr("Zoom").into(),
                Slider::new(
                    "sticker-zoom",
                    (self.framing.zoom - 1.0) / (MOST_ZOOM - 1.0),
                )
                .on_change(move |fraction, _, cx| {
                    let _ = zoom.update(cx, |this, cx| {
                        let framing = Framing {
                            zoom: 1.0 + fraction * (MOST_ZOOM - 1.0),
                            ..this.framing
                        };
                        this.reframe(framing, cx);
                    });
                }),
                theme,
            ))
    }

    /// The sound the sticker plays, and which stretch of it.
    fn sound_tools(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let Some(sound) = &self.sound else {
            return div().flex().child(Self::add_words_button(cx)).child(
                Button::new("sticker-sound")
                    .icon(Icon::Waveform)
                    .label(cx.tr("Add a sound"))
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(|_, _, _, cx| Self::pick(cx, Self::take_sound))),
            );
        };
        let playing = self.playing.is_some();
        let whole = sound.whole();
        let named = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                Button::new("sticker-play")
                    .icon(if playing { Icon::Pause } else { Icon::Play })
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr(if playing { "Stop" } else { "Play" }))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_sound(cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(sound.name.clone()),
            )
            .child(
                Button::new("sticker-no-sound")
                    .icon(Icon::Close)
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr("Remove the sound"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sound = None;
                        this.playing = None;
                        cx.notify();
                    })),
            );
        let adding = Self::add_words_button(cx);
        let label = |template: &'static str, seconds: f32| -> SharedString {
            fill(cx.tr(template), &[("seconds", &format!("{seconds:.1}"))]).into()
        };
        let (starting, lasting) = (cx.weak_entity(), cx.weak_entity());
        let start = Slider::new("sticker-sound-start", sound.start / whole).on_change(
            move |fraction, _, cx| {
                let _ = starting.update(cx, |this, cx| {
                    this.cut_sound(|sound| sound.start = fraction * sound.whole(), cx);
                });
            },
        );
        let length = Slider::new("sticker-sound-length", sound.length / LONGEST_SOUND).on_change(
            move |fraction, _, cx| {
                let _ = lasting.update(cx, |this, cx| {
                    this.cut_sound(|sound| sound.length = fraction * LONGEST_SOUND, cx);
                });
            },
        );
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex().child(adding))
            .child(named)
            .child(slider_row(
                label("Starts at {seconds} s", sound.start),
                start,
                theme,
            ))
            .child(slider_row(
                label("Lasts {seconds} s", sound.length),
                length,
                theme,
            ))
    }

    fn actions(&self, cx: &mut Context<Self>) -> Div {
        let ready = self.source.is_some() && self.busy == 0;
        div()
            .flex()
            .justify_end()
            .gap_2()
            .when(!ready, |actions| actions.opacity(0.5))
            .child(
                Button::new("sticker-made-pack")
                    .label(cx.tr("Keep in packs"))
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(|this, _, window, cx| this.make(Then::Pack, window, cx))),
            )
            .child(
                Button::new("sticker-made-favorite")
                    .label(cx.tr("Add to favorites"))
                    .variant(ButtonVariant::Secondary)
                    .on_click(
                        cx.listener(|this, _, window, cx| this.make(Then::Favorite, window, cx)),
                    ),
            )
            .child(
                Button::new("sticker-made-send")
                    .icon(Icon::Send)
                    .label(cx.tr("Send"))
                    .variant(ButtonVariant::Primary)
                    .on_click(cx.listener(|this, _, window, cx| this.make(Then::Send, window, cx))),
            )
    }
}

/// A slider under its name.
pub(super) fn slider_row(label: SharedString, slider: Slider, theme: Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .w(px(110.0))
                .flex_none()
                .text_size(px(13.0))
                .text_color(rgb(theme.muted))
                .child(label),
        )
        .child(div().flex_1().child(slider))
}
