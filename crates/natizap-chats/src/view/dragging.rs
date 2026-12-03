//! A chat dragged out of the list, to be let go where it should open.

use gpui::prelude::*;
use gpui::{App, Context, Entity, FontWeight, Pixels, Point, SharedString, Window, div, px, rgb};
use natizap_ui::theme::ActiveTheme as _;

use crate::list::ChatRow;

/// A chat being dragged out of the list: the window opens it where it is
/// let go, in a pane or split off one.
#[derive(Debug, Clone)]
pub struct DraggedChat(pub ChatRow);

/// What follows the pointer while a chat is dragged: its name on glass.
pub(super) struct DragChip {
    title: SharedString,
    /// Where in the row it was taken: the drag is drawn from the row's
    /// corner, so the chip is moved this far to sit at the pointer.
    grip: Point<Pixels>,
}

impl DragChip {
    /// The chip for `dragged`, built as the drag starts.
    pub(super) fn of(
        dragged: &DraggedChat,
        grip: Point<Pixels>,
        _: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let title = dragged.0.title.clone();
        cx.new(|_| Self { title, grip })
    }
}

impl Render for DragChip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let chip = theme.glass(
            div()
                .px_3()
                .py_1p5()
                .max_w(px(260.0))
                .truncate()
                .rounded_full()
                .bg(rgb(theme.raised))
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme.text))
                .child(self.title.clone()),
        );
        div()
            .pl(self.grip.x + px(12.0))
            .pt(self.grip.y + px(12.0))
            .child(chip)
    }
}
