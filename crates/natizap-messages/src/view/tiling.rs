//! A conversation among others in the chat area's panes: its header moves
//! its pane when dragged, and holds the buttons maximizing and closing it.

use gpui::prelude::*;
use gpui::{App, Context, Div, Entity, Pixels, Point, SharedString, Window, div};
use natizap_ui::Tr as _;
use natizap_ui::{Button, ButtonVariant, DragChip, Icon};

use super::{ChatClosed, ConversationView};
use crate::log::Pane;

/// How the conversation's pane sits in the chat area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tiling {
    /// The only pane: nothing to move, maximize or close it from.
    #[default]
    Alone,
    /// Beside other panes.
    Tiled,
    /// Filling the area, the other panes waiting behind it.
    Maximized,
}

/// A pane dragged by its conversation's header, to be let go where it
/// should move.
#[derive(Debug, Clone)]
pub struct DraggedPane {
    /// The pane moving.
    pub pane: Pane,
    /// Its chat's name, which follows the pointer.
    pub title: SharedString,
}

impl DraggedPane {
    fn chip(&self, grip: Point<Pixels>, _: &mut Window, cx: &mut App) -> Entity<DragChip> {
        DragChip::new(self.title.clone(), grip, cx)
    }
}

/// The user asked to maximize the conversation's pane, or to give the
/// other panes their room back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaximizeToggled;

impl ConversationView {
    /// Tells the conversation how its pane sits among the others.
    pub fn set_tiling(&mut self, tiling: Tiling, cx: &mut Context<Self>) {
        if self.tiling != tiling {
            self.tiling = tiling;
            cx.notify();
        }
    }

    /// `header`, made to drag its pane while there are others.
    pub(super) fn dragging_pane<E: StatefulInteractiveElement>(
        &self,
        header: E,
        title: SharedString,
    ) -> E {
        if self.tiling == Tiling::Alone {
            return header;
        }
        let dragged = DraggedPane {
            pane: self.pane,
            title,
        };
        header.on_drag(dragged, DraggedPane::chip)
    }

    /// The buttons maximizing and closing the pane, while there are others.
    pub(super) fn pane_buttons(&self, cx: &mut Context<Self>) -> Option<Div> {
        // An id for each, so the tooltip shown is the button's own.
        let (id, icon, tip) = match self.tiling {
            Tiling::Alone => return None,
            Tiling::Tiled => ("pane-maximize", Icon::FullScreen, "Maximize"),
            Tiling::Maximized => ("pane-restore", Icon::FullScreenExit, "Restore"),
        };
        Some(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    Button::new(id)
                        .icon(icon)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .tooltip(cx.tr(tip))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(MaximizeToggled))),
                )
                .child(
                    Button::new("pane-close")
                        .icon(Icon::Close)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .tooltip(cx.tr("Close"))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ChatClosed))),
                ),
        )
    }
}
