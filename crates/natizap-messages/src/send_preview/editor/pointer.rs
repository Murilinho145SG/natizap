//! What presses and drags on the photo do, for each tool.

use gpui::prelude::*;
use gpui::{Context, Focusable as _, Pixels, Point, Window};
use natizap_drawing::INKS;
use natizap_ui::{Submitted, TextInput};

use super::edit::{Area, Op, Spot};
use super::{CORNER_REACH, Drag, ImageEditor, Tool, Writing};

impl ImageEditor {
    /// The point of the photo under `position`, kept on the photo.
    fn spot_at(&self, position: Point<Pixels>) -> Spot {
        let stage = self.placed.get().photo;
        let fraction = |offset: Pixels, side: Pixels| {
            if side > Pixels::ZERO {
                offset / side
            } else {
                0.0
            }
        };
        Spot::new(
            fraction(position.x - stage.origin.x, stage.size.width),
            fraction(position.y - stage.origin.y, stage.size.height),
        )
    }

    pub(super) fn press(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spot = self.spot_at(position);
        self.drag = Some(match self.tool {
            Tool::Draw => Drag::Line(vec![spot]),
            Tool::Hide => Drag::Hide {
                from: spot,
                to: spot,
            },
            Tool::Crop => self.crop_drag(spot, position),
            Tool::Text => {
                self.write_at(spot, window, cx);
                Drag::Text
            }
        });
        cx.notify();
    }

    /// What a press at `spot` does to the crop: takes a corner, moves it,
    /// or starts a new one.
    fn crop_drag(&self, spot: Spot, position: Point<Pixels>) -> Drag {
        let stage = self.placed.get().photo;
        let crop = self.crop;
        let corners = [
            (
                Spot::new(crop.x, crop.y),
                Spot::new(crop.x + crop.w, crop.y + crop.h),
            ),
            (
                Spot::new(crop.x + crop.w, crop.y),
                Spot::new(crop.x, crop.y + crop.h),
            ),
            (
                Spot::new(crop.x, crop.y + crop.h),
                Spot::new(crop.x + crop.w, crop.y),
            ),
            (
                Spot::new(crop.x + crop.w, crop.y + crop.h),
                Spot::new(crop.x, crop.y),
            ),
        ];
        let on_screen = |spot: Spot| {
            gpui::point(
                stage.origin.x + stage.size.width * spot.x,
                stage.origin.y + stage.size.height * spot.y,
            )
        };
        for (corner, opposite) in corners {
            let distance = on_screen(corner) - position;
            let reach = f32::from(distance.x).hypot(f32::from(distance.y));
            if reach <= CORNER_REACH {
                return Drag::CropCorner { fixed: opposite };
            }
        }
        if crop.contains(spot) {
            Drag::CropMove { last: spot }
        } else {
            Drag::CropNew { from: spot }
        }
    }

    /// Starts writing words at `spot`, or moves the words being written
    /// there.
    fn write_at(&mut self, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(writing) = &mut self.writing {
            writing.at = spot;
            return;
        }
        let input = cx.new(|cx| TextInput::new("Write something", cx));
        cx.subscribe_in(&input, window, |this, _, _: &Submitted, window, cx| {
            this.settle(cx);
            window.focus(&this.focus, cx);
            cx.notify();
        })
        .detach();
        let focus = input.focus_handle(cx);
        window.focus(&focus, cx);
        self.writing = Some(Writing { at: spot, input });
    }

    pub(super) fn drag_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let spot = self.spot_at(position);
        let ratio = self.ratio.value();
        match &mut self.drag {
            None => return,
            Some(Drag::Line(points)) => points.push(spot),
            Some(Drag::Hide { to, .. }) => *to = spot,
            Some(Drag::CropNew { from }) => {
                self.crop = Area::spanning(*from, spot, ratio, self.aspect);
            }
            Some(Drag::CropCorner { fixed }) => {
                self.crop = Area::spanning(*fixed, spot, ratio, self.aspect);
            }
            Some(Drag::CropMove { last }) => {
                self.crop = self.crop.moved(spot.x - last.x, spot.y - last.y);
                *last = spot;
            }
            Some(Drag::Text) => {
                if let Some(writing) = &mut self.writing {
                    writing.at = spot;
                }
            }
        }
        cx.notify();
    }

    pub(super) fn release(&mut self, cx: &mut Context<Self>) {
        match self.drag.take() {
            Some(Drag::Line(points)) => self.push(
                Op::Stroke {
                    points,
                    color: INKS[self.ink],
                    width: self.weight.line(),
                },
                cx,
            ),
            Some(Drag::Hide { from, to }) => {
                let area = Area::spanning(from, to, None, self.aspect);
                if !area.is_speck() {
                    self.push(Op::Pixelate(area), cx);
                }
            }
            Some(Drag::CropNew { .. } | Drag::CropCorner { .. }) if self.crop.is_speck() => {
                self.crop = Area::largest(self.ratio.value(), self.aspect);
            }
            Some(_) | None => {}
        }
        cx.notify();
    }
}
