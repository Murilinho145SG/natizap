//! How the photo editor is drawn: the photo with what is being drawn,
//! cropped or hidden over it, the tools below and undo and done above.

use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, Context, Corners, Div, FontWeight, Hsla, KeyDownEvent, MouseButton, PathBuilder,
    Pixels, Window, canvas, div, fill, point, px, rgb, rgba, size,
};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Button, ButtonSize, ButtonVariant, Icon, Tr as _};

use super::edit::{Area, Spot};
use super::{Drag, INKS, ImageEditor, Placed, Ratio, Tool, Weight};
use crate::keys::{RedoEdit, UndoEdit};

/// What is outside the crop is dimmed this much.
const OUTSIDE_CROP: u32 = 0x00_00_00_99;
/// A corner handle's side.
const HANDLE: f32 = 12.0;

impl Render for ImageEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        for image in self.retired.drain(..) {
            if let Err(error) = window.drop_image(image) {
                tracing::debug!(%error, "could not free an edited photo");
            }
        }
        div()
            .track_focus(&self.focus)
            .key_context("ImageEditor")
            .on_action(cx.listener(|this, _: &UndoEdit, _, cx| this.undo(cx)))
            .on_action(cx.listener(|this, _: &RedoEdit, _, cx| this.redo(cx)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.escape(window, cx);
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.pane))
            .child(self.top_bar(cx))
            .child(self.stage(cx))
            .child(self.tools(cx))
    }
}

impl ImageEditor {
    /// Cancel, undo and redo, and done.
    fn top_bar(&self, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let faded = |enabled: bool| if enabled { 1.0 } else { 0.35 };
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_4()
            .py_3()
            .child(
                Button::new("cancel-edit")
                    .icon(Icon::Close)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr("Cancel"))
                    .on_click(cx.listener(|_, _, _, cx| Self::cancel(cx))),
            )
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::MEDIUM)
                    .child(cx.tr("Edit photo").to_owned()),
            )
            .when(self.failed, |bar| {
                bar.child(
                    div()
                        .text_size(px(12.5))
                        .text_color(rgb(theme.alert))
                        .child(cx.tr("Could not edit this photo").to_owned()),
                )
            })
            .child(
                div().opacity(faded(self.can_undo())).child(
                    Button::new("undo-edit")
                        .icon(Icon::Undo)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .tooltip(cx.tr("Undo"))
                        .on_click(cx.listener(|this, _, _, cx| this.undo(cx))),
                ),
            )
            .child(
                div().opacity(faded(self.can_redo())).child(
                    Button::new("redo-edit")
                        .icon(Icon::Redo)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .tooltip(cx.tr("Redo"))
                        .on_click(cx.listener(|this, _, _, cx| this.redo(cx))),
                ),
            )
            .child(
                Button::new("finish-edit")
                    .label(if self.saving.is_some() {
                        cx.tr("Saving…").to_owned()
                    } else {
                        cx.tr("Done").to_owned()
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.done(cx))),
            )
    }

    /// The photo, as large as fits, and what is being done to it.
    fn stage(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shown.clone();
        let placed = self.placed.clone();
        let aspect = self.aspect;
        let overlay = self.overlay();
        div()
            .id("edit-stage")
            .relative()
            .flex_1()
            .min_h_0()
            .m_6()
            .cursor_crosshair()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                    this.press(event.position, window, cx);
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                if event.dragging() {
                    this.drag_to(event.position, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.release(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.release(cx)),
            )
            .child(
                canvas(
                    move |bounds, _, _| {
                        let fitted = fit(bounds, aspect);
                        placed.set(Placed {
                            photo: fitted,
                            stage: bounds,
                        });
                        fitted
                    },
                    move |_, fitted, window, _| {
                        if let Some(shown) = shown
                            && let Err(error) = window.paint_image(
                                fitted,
                                fitted,
                                Corners::all(px(6.0)),
                                Arc::clone(&shown),
                                0,
                                false,
                            )
                        {
                            tracing::debug!(%error, "could not draw the photo being edited");
                        }
                        overlay.paint(fitted, window);
                    },
                )
                .size_full(),
            )
            .children(self.writing_field())
    }

    /// What the overlay draws this frame, copied out of the editor.
    fn overlay(&self) -> Overlay {
        let line = match &self.drag {
            Some(Drag::Line(points)) => Some((points.clone(), INKS[self.ink], self.weight.line())),
            _ => None,
        };
        let hiding = match &self.drag {
            Some(Drag::Hide { from, to }) => Some(Area::spanning(*from, *to, None, self.aspect)),
            _ => None,
        };
        Overlay {
            line,
            hiding,
            crop: (self.tool == Tool::Crop).then_some(self.crop),
        }
    }

    /// The field words are typed into, where they will be written.
    fn writing_field(&self) -> Option<Div> {
        let writing = self.writing.as_ref()?;
        let Placed { photo, stage } = self.placed.get();
        let text_size = photo.size.width.min(photo.size.height) * self.weight.text();
        let line = text_size * 1.25;
        // The field sits inside the stage, so it is placed from the
        // stage's corner.
        let left = photo.origin.x - stage.origin.x + photo.size.width * writing.at.x;
        let top = photo.origin.y - stage.origin.y + photo.size.height * writing.at.y - line / 2.0;
        Some(
            div()
                .absolute()
                .left(left)
                .top(top)
                .w((photo.right() - stage.origin.x - left).max(px(40.0)))
                .h(line)
                .line_height(line)
                .text_size(text_size)
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(INKS[self.ink]))
                // A press in the field moves its cursor, not the words.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(writing.input.clone()),
        )
    }

    /// The tools, turning and mirroring, and the choices of the tool in
    /// use: colors and thickness, or the crop's shape.
    fn tools(&self, cx: &mut Context<Self>) -> Div {
        let tool = |id: &'static str, icon: Icon, which: Tool, tip: &'static str| {
            Button::new(id)
                .icon(icon)
                .size(ButtonSize::Large)
                .variant(ButtonVariant::Ghost)
                .round()
                .selected(self.tool == which)
                .tooltip(cx.tr(tip))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_tool(which, window, cx);
                }))
        };
        let tools = div()
            .flex()
            .items_center()
            .justify_center()
            .gap_2()
            .child(tool("crop-tool", Icon::Crop, Tool::Crop, "Crop"))
            .child(tool("draw-tool", Icon::Brush, Tool::Draw, "Draw"))
            .child(tool("text-tool", Icon::Text, Tool::Text, "Write"))
            .child(tool("hide-tool", Icon::Blur, Tool::Hide, "Hide part"))
            .child(div().w(px(12.0)))
            .child(
                Button::new("rotate-photo")
                    .icon(Icon::Rotate)
                    .size(ButtonSize::Large)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr("Rotate"))
                    .on_click(cx.listener(|this, _, _, cx| this.turn(cx))),
            )
            .child(
                Button::new("flip-photo")
                    .icon(Icon::Flip)
                    .size(ButtonSize::Large)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr("Mirror"))
                    .on_click(cx.listener(|this, _, _, cx| this.mirror(cx))),
            );
        let choices = match self.tool {
            Tool::Crop => self.ratios(cx),
            Tool::Draw | Tool::Text => self.inks(cx),
            Tool::Hide => div()
                .text_size(px(12.5))
                .text_color(rgb(cx.theme().muted))
                .child(cx.tr("Drag over what should not be seen").to_owned()),
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .px_6()
            .pb_5()
            .child(div().h(px(32.0)).flex().items_center().child(choices))
            .child(tools)
    }

    /// The crop's shapes.
    fn ratios(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .gap_2()
            .children(Ratio::ALL.into_iter().map(|ratio| {
                Button::new(ratio.label())
                    .label(cx.tr(ratio.label()).to_owned())
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Secondary)
                    .selected(self.ratio == ratio)
                    .on_click(cx.listener(move |this, _, _, cx| this.choose_ratio(ratio, cx)))
            }))
    }

    /// The inks and the thicknesses.
    fn inks(&self, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let swatches = INKS.iter().enumerate().map(|(index, &ink)| {
            let chosen = index == self.ink;
            div()
                .id(("ink", index))
                .size(px(22.0))
                .rounded_full()
                .bg(rgb(ink))
                .border_2()
                .border_color(rgb(if chosen { theme.accent } else { theme.line }))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.choose_ink(index, cx)))
        });
        let weights = Weight::ALL.into_iter().enumerate().map(|(index, weight)| {
            let chosen = weight == self.weight;
            let dot = weight.line() * 600.0;
            div()
                .id(("weight", index))
                .size(px(26.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme.capsule())
                .when(chosen, |button| button.bg(rgb(theme.raised)))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.choose_weight(weight, cx)))
                .child(div().size(px(dot)).rounded_full().bg(rgb(theme.text)))
        });
        div()
            .flex()
            .items_center()
            .gap_2()
            .children(swatches)
            .child(div().w(px(10.0)))
            .children(weights)
    }
}

/// The largest rectangle `aspect` wide for each unit high that fits
/// `bounds`, centered in it.
fn fit(bounds: Bounds<Pixels>, aspect: f32) -> Bounds<Pixels> {
    let aspect = aspect.max(0.01);
    let width = bounds.size.width.min(bounds.size.height * aspect);
    let height = width / aspect;
    Bounds::new(
        point(
            bounds.origin.x + (bounds.size.width - width) / 2.0,
            bounds.origin.y + (bounds.size.height - height) / 2.0,
        ),
        size(width, height),
    )
}

/// What is drawn over the photo.
struct Overlay {
    line: Option<(Vec<Spot>, u32, f32)>,
    hiding: Option<Area>,
    crop: Option<Area>,
}

impl Overlay {
    fn paint(self, photo: Bounds<Pixels>, window: &mut Window) {
        let at = |spot: Spot| {
            point(
                photo.origin.x + photo.size.width * spot.x,
                photo.origin.y + photo.size.height * spot.y,
            )
        };
        let rect = |area: Area| {
            Bounds::new(
                at(Spot::new(area.x, area.y)),
                size(photo.size.width * area.w, photo.size.height * area.h),
            )
        };
        let shorter = photo.size.width.min(photo.size.height);
        if let Some((points, color, width)) = self.line {
            let mut path = PathBuilder::stroke(shorter * width);
            if let gpui::PathStyle::Stroke(options) = &mut path.style {
                options.line_cap = gpui::LineCap::Round;
                options.line_join = gpui::LineJoin::Round;
            }
            if let Some((first, rest)) = points.split_first() {
                path.move_to(at(*first));
                if rest.is_empty() {
                    path.line_to(at(*first) + point(px(0.01), px(0.0)));
                }
                for spot in rest {
                    path.line_to(at(*spot));
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(color));
            }
        }
        if let Some(area) = self.hiding {
            window.paint_quad(
                fill(rect(area), rgba(0xff_ff_ff_33))
                    .border_widths(px(1.5))
                    .border_color(Hsla::white()),
            );
        }
        if let Some(crop) = self.crop {
            let inside = rect(crop);
            let dim = rgba(OUTSIDE_CROP);
            let (left, top) = (photo.origin.x, photo.origin.y);
            let (right, bottom) = (photo.right(), photo.bottom());
            for shade in [
                Bounds::from_corners(point(left, top), point(right, inside.top())),
                Bounds::from_corners(point(left, inside.bottom()), point(right, bottom)),
                Bounds::from_corners(
                    point(left, inside.top()),
                    point(inside.left(), inside.bottom()),
                ),
                Bounds::from_corners(
                    point(inside.right(), inside.top()),
                    point(right, inside.bottom()),
                ),
            ] {
                window.paint_quad(fill(shade, dim));
            }
            window.paint_quad(
                fill(inside, rgba(0))
                    .border_widths(px(1.5))
                    .border_color(Hsla::white()),
            );
            for corner in [
                inside.origin,
                inside.top_right(),
                inside.bottom_left(),
                inside.bottom_right(),
            ] {
                let half = px(HANDLE / 2.0);
                window.paint_quad(
                    fill(
                        Bounds::new(corner - point(half, half), size(px(HANDLE), px(HANDLE))),
                        Hsla::white(),
                    )
                    .corner_radii(px(3.0)),
                );
            }
        }
    }
}
