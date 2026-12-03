//! The edges of the window's parts the user drags to resize them: the
//! side column's, folding the chat list to its pictures, and a profile's
//! beside the conversation. The sizes are the shared `Layout`'s.

use gpui::prelude::*;
use gpui::{
    ClickEvent, Context, Div, DragMoveEvent, FocusHandle, KeyDownEvent, MouseButton, Window, div,
    px,
};
use natizap_layout::Part;
use natizap_ui::theme::Theme;
use natizap_ui::{HANDLE_THICKNESS, HandleState, ResizeAxis, Resizing, resize_handle};

use super::{Place, Root};

/// How far an arrow key moves an edge; with Shift, four times as far.
const NUDGE: f32 = 16.0;

/// The keyboard focus of each edge, which the arrow keys then move.
pub(super) struct Arrangement {
    side: FocusHandle,
    profile: FocusHandle,
    /// The edge holding the keyboard, as of the last frame.
    focused: Option<Part>,
}

impl Arrangement {
    pub(super) fn new(cx: &mut Context<Root>) -> Self {
        Self {
            side: cx.focus_handle(),
            profile: cx.focus_handle(),
            focused: None,
        }
    }

    /// Notes which edge holds the keyboard, before the frame is drawn.
    pub(super) fn note_focus(&mut self, window: &Window) {
        self.focused = [(Part::Side, &self.side), (Part::Profile, &self.profile)]
            .into_iter()
            .find(|(_, focus)| focus.is_focused(window))
            .map(|(part, _)| part);
    }

    fn focus(&self, part: Part) -> &FocusHandle {
        match part {
            Part::Side => &self.side,
            Part::Profile => &self.profile,
        }
    }
}

/// The name of `part`'s handle, which tells its drags from the others'.
fn handle_id(part: Part) -> &'static str {
    match part {
        Part::Side => "resize-side",
        Part::Profile => "resize-profile",
    }
}

/// Which way growing `part` moves its edge: right for the side column,
/// whose left edge stays, left for a profile, whose right edge stays.
fn grows_right(part: Part) -> bool {
    part == Part::Side
}

/// When a profile's width is as wide as the side column, so the window
/// narrows evenly.
const PLACE_WIDTH: f32 = 380.0;

impl Root {
    /// How wide `part` is. Places other than the chats cannot fold, so the
    /// side column shows them at a usual width while the list is folded.
    pub(super) fn width_of(&self, part: Part, cx: &gpui::App) -> f32 {
        let span = self.shared.layout.read(cx).span(part);
        let chats = self.place == Place::Chats && !self.own_shown;
        if part == Part::Side && span.is_folded() && !chats {
            PLACE_WIDTH
        } else {
            span.size()
        }
    }

    /// `sheet`, the part `part` is drawn on, resizing as its handle is
    /// dragged: the edge away from its handle stays.
    pub(super) fn resizable(part: Part, sheet: Div, cx: &mut Context<Self>) -> Div {
        sheet.on_drag_move(
            cx.listener(move |this, event: &DragMoveEvent<Resizing>, _, cx| {
                if event.drag(cx).0 != handle_id(part) {
                    return;
                }
                let (x, bounds) = (event.event.position.x, event.bounds);
                let reach = if grows_right(part) {
                    x - bounds.left()
                } else {
                    bounds.right() - x
                };
                let wanted = f32::from(reach) - HANDLE_THICKNESS / 2.0;
                this.shared
                    .layout
                    .update(cx, |layout, _| layout.drag(part, wanted));
                this.resized(cx);
            }),
        )
    }

    /// `part`'s handle: dragged, or moved with the arrow keys once
    /// clicked; a double click folds the side column or opens it again.
    pub(super) fn handle(
        &self,
        part: Part,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let state = if self.shared.layout.read(cx).resizing() == Some(part) {
            HandleState::Dragged
        } else if self.arrangement.focused == Some(part) {
            HandleState::Focused
        } else {
            HandleState::Idle
        };
        let focus = self.arrangement.focus(part).clone();
        resize_handle(handle_id(part), ResizeAxis::Across, state, theme)
            .track_focus(&focus)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&focus, cx);
            })
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                let step = if event.keystroke.modifiers.shift {
                    4.0 * NUDGE
                } else {
                    NUDGE
                };
                let delta = match event.keystroke.key.as_str() {
                    "right" => step,
                    "left" => -step,
                    _ => return,
                };
                let delta = if grows_right(part) { delta } else { -delta };
                this.shared
                    .layout
                    .update(cx, |layout, cx| layout.nudge(part, delta, cx));
                this.resized(cx);
                cx.stop_propagation();
            }))
            .on_click(cx.listener(move |this, click: &ClickEvent, _, cx| {
                if click.click_count() == 2 {
                    this.shared
                        .layout
                        .update(cx, |layout, cx| layout.toggle(part, cx));
                    this.resized(cx);
                }
            }))
    }

    /// Ends a drag of a handle, wherever it was let go, keeping the size.
    pub(super) fn end_resizing(&mut self, cx: &mut Context<Self>) {
        if self
            .shared
            .layout
            .update(cx, |layout, cx| layout.settle(cx))
        {
            cx.notify();
        }
    }

    /// Tells the chat list whether it is folded, and redraws.
    fn resized(&mut self, cx: &mut Context<Self>) {
        let folded = self.shared.layout.read(cx).span(Part::Side).is_folded();
        self.chat_list
            .update(cx, |list, cx| list.set_folded(folded, cx));
        cx.notify();
    }
}

/// Room between two parts where a handle sits, kept when there is no
/// handle, so nothing moves.
pub(super) fn handle_room() -> Div {
    div().w(px(HANDLE_THICKNESS)).flex_none()
}
