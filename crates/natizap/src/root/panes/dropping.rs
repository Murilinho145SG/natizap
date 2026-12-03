//! Chats dragged from the list onto the panes: let go in a pane, the chat
//! opens there; on its edge, it opens in a pane split off it. A chat
//! already on screen moves its pane instead.

use gpui::prelude::*;
use gpui::{Context, Div, DragMoveEvent, Window, div, px, rgb};
use natizap_chats::{ChatRow, DraggedChat};
use natizap_layout::{Landing, PaneId, Rect};
use natizap_ui::theme::Theme;

use super::{RIM_RADIUS, pane};
use crate::root::Root;

impl Root {
    /// `container`, the chat area, taking chats dragged from the list.
    pub(super) fn taking_chats(container: Div, cx: &mut Context<Self>) -> Div {
        container
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedChat>, _, cx| {
                    let bounds = event.bounds;
                    let landing = bounds.contains(&event.event.position).then(|| {
                        let at = event.event.position - bounds.origin;
                        let showing = this.pane_showing(&event.drag(cx).0, cx);
                        let area = this.panes.rect();
                        this.panes
                            .tree
                            .landing(f32::from(at.x), f32::from(at.y), area, showing)
                    });
                    let landing = landing.flatten();
                    if this.panes.landing != landing {
                        this.panes.landing = landing;
                        cx.notify();
                    }
                }),
            )
            .on_drop(cx.listener(|this, DraggedChat(row), window, cx| {
                if let Some(landing) = this.panes.landing.take() {
                    this.land_chat(row, landing, window, cx);
                }
                cx.notify();
            }))
    }

    /// The pane showing `row`'s chat, if one is.
    fn pane_showing(&self, row: &ChatRow, cx: &Context<Self>) -> Option<PaneId> {
        self.messages
            .read(cx)
            .open_chats()
            .find(|(_, open)| open.id == row.id)
            .map(|(pane, _)| PaneId(pane.number()))
    }

    /// Opens `row`'s chat where it was let go.
    fn land_chat(
        &mut self,
        row: &ChatRow,
        landing: Landing,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let area = self.panes.rect();
        match (self.pane_showing(row, cx), landing.edge) {
            (Some(showing), Some(edge)) => {
                self.panes.tree.move_pane(showing, landing.pane, edge, area);
                self.after_rearranging(cx);
            }
            (Some(showing), None) => {
                self.panes.tree.swap(showing, landing.pane);
                self.panes.tree.focus(showing);
                self.after_rearranging(cx);
            }
            (None, Some(edge)) => {
                let Some(split) = self.panes.tree.split(landing.pane, edge, area) else {
                    return;
                };
                let view = Self::pane_view(
                    pane(split),
                    &self.wiring(),
                    self.shared.spelling.clone(),
                    window,
                    cx,
                );
                self.panes.views.insert(split, view);
                self.offer_plans(cx);
                self.history.visit(row.id.clone());
                self.open_chat(row, cx);
            }
            (None, None) => {
                self.panes.tree.focus(landing.pane);
                self.history.visit(row.id.clone());
                self.open_chat(row, cx);
            }
        }
    }

    /// Tells the list which chat holds the keyboard after the panes moved.
    fn after_rearranging(&mut self, cx: &mut Context<Self>) {
        self.profile = None;
        self.light_focused(cx);
        cx.notify();
    }
}

/// The part of the chat area a drop would fill, shown before it is let go.
pub(super) fn landing_shade(rect: Rect, theme: Theme) -> Div {
    let placed = || {
        div()
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.width))
            .h(px(rect.height))
            .rounded(px(RIM_RADIUS))
    };
    div()
        .absolute()
        .inset_0()
        .child(placed().bg(rgb(theme.accent)).opacity(0.14))
        .child(placed().border_2().border_color(rgb(theme.accent)))
}
