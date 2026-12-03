//! How the window's parts are sized as the user drags their edges: the
//! side column now, folding to a column of pictures.

use gpui::prelude::*;
use gpui::{ClickEvent, Context, Div, DragMoveEvent, div, px};
use natizap_ui::theme::Theme;
use natizap_ui::{HANDLE_THICKNESS, ResizeAxis, Resizing, Span, resize_handle};

use super::{Place, Root};

/// The narrowest the side column opens: the chat list's filter chips
/// fit side by side, in English and in Portuguese.
const LEAST_SIDE: f32 = 330.0;

/// The side column's handle.
const SIDE_HANDLE: &str = "side-column";

/// The sizes the user gave the window's parts.
pub(super) struct Arrangement {
    /// The side column's width: the chat list folds to its pictures.
    side: Span,
    /// The handle being dragged, if one is.
    resizing: Option<&'static str>,
}

impl Arrangement {
    pub(super) fn new() -> Self {
        Self {
            side: Span::new(380.0, LEAST_SIDE, 480.0, 200.0, 72.0),
            resizing: None,
        }
    }
}

/// The side column's width when it shows a place other than the chats,
/// which cannot fold.
const PLACE_WIDTH: f32 = 380.0;

impl Root {
    /// How wide the side column is: as the user dragged it for the chats,
    /// never folded for the other places.
    pub(super) fn side_width(&self) -> f32 {
        let side = self.arrangement.side;
        if self.place == Place::Chats && !self.own_shown {
            side.size()
        } else if side.is_folded() {
            PLACE_WIDTH
        } else {
            side.size()
        }
    }

    /// `column` resizing as its handle is dragged: its left edge stays and
    /// its right edge follows the pointer.
    pub(super) fn resizable_side(column: Div, cx: &mut Context<Self>) -> Div {
        column.on_drag_move(cx.listener(|this, event: &DragMoveEvent<Resizing>, _, cx| {
            if event.drag(cx).0 != SIDE_HANDLE {
                return;
            }
            let wanted =
                f32::from(event.event.position.x - event.bounds.left()) - HANDLE_THICKNESS / 2.0;
            this.arrangement.side.drag_to(wanted);
            this.arrangement.resizing = Some(SIDE_HANDLE);
            this.side_resized(cx);
        }))
    }

    /// The handle on the side column's edge, which folds or opens the
    /// chat list when double clicked.
    pub(super) fn side_handle(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let dragged = self.arrangement.resizing == Some(SIDE_HANDLE);
        resize_handle(SIDE_HANDLE, ResizeAxis::Across, dragged, theme).on_click(cx.listener(
            |this, click: &ClickEvent, _, cx| {
                if click.click_count() == 2 {
                    this.arrangement.side.toggle();
                    this.side_resized(cx);
                }
            },
        ))
    }

    /// Ends a drag of a handle, wherever it was let go.
    pub(super) fn end_resizing(&mut self, cx: &mut Context<Self>) {
        if self.arrangement.resizing.take().is_some() {
            cx.notify();
        }
    }

    /// Tells the chat list whether it is folded, and redraws.
    fn side_resized(&mut self, cx: &mut Context<Self>) {
        let folded = self.arrangement.side.is_folded();
        self.chat_list
            .update(cx, |list, cx| list.set_folded(folded, cx));
        cx.notify();
    }
}

/// Room between the side column and what is beside it, where its handle
/// sits; kept when there is no handle, so nothing moves.
pub(super) fn handle_room() -> Div {
    div().w(px(HANDLE_THICKNESS)).flex_none()
}
