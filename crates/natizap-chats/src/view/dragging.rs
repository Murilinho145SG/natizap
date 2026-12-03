//! A chat dragged out of the list, to be let go where it should open.

use gpui::{App, Entity, Pixels, Point, Window};
use natizap_ui::DragChip;

use crate::list::ChatRow;

/// A chat being dragged out of the list: the window opens it where it is
/// let go, in a pane or split off one.
#[derive(Debug, Clone)]
pub struct DraggedChat(pub ChatRow);

impl DraggedChat {
    /// The chip following the drag, as `on_drag` builds it.
    pub(super) fn chip(
        &self,
        grip: Point<Pixels>,
        _: &mut Window,
        cx: &mut App,
    ) -> Entity<DragChip> {
        DragChip::new(self.0.title.clone(), grip, cx)
    }
}
