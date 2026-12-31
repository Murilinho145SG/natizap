//! What follows the pointer while something is dragged to be let go
//! elsewhere: its name on a chip of glass.

use gpui::prelude::*;
use gpui::{
    App, Context, Div, Entity, FontWeight, Pixels, Point, SharedString, Window, div, px, rgb,
};

use crate::theme::{ActiveTheme as _, Theme};

/// How far from the pointer the chip sits, so it does not hide what is
/// under it.
const NUDGE: f32 = 12.0;

/// The chip following a drag of something named `title`.
#[derive(Debug)]
pub struct DragChip {
    title: SharedString,
    /// Where in its element the drag was taken: GPUI draws the drag from
    /// the element's corner, so the chip is moved this far to sit at the
    /// pointer.
    grip: Point<Pixels>,
}

impl DragChip {
    /// The chip for a drag of `title` taken at `grip`, as `on_drag`'s
    /// constructor gets it.
    pub fn new(title: SharedString, grip: Point<Pixels>, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { title, grip })
    }
}

impl Render for DragChip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .pl(self.grip.x + px(NUDGE))
            .pt(self.grip.y + px(NUDGE))
            .child(chip(self.title.clone(), *cx.theme()))
    }
}

/// The chip itself.
fn chip(title: SharedString, theme: Theme) -> Div {
    theme.glass(
        div()
            .px_3()
            .py_1p5()
            .max_w(px(260.0))
            .truncate()
            .rounded(theme.capsule())
            .bg(rgb(theme.raised))
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(theme.text))
            .child(title),
    )
}

/// The chip, for the gallery to show.
pub(crate) fn drag_chip_demo(theme: Theme) -> Div {
    div().flex().child(chip("Design team".into(), theme))
}
