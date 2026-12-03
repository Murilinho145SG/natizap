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

/// From this wide, the chat list, the conversation and a profile all
/// fit side by side.
const WIDE: f32 = 1280.0;
/// Below this wide, the side column leaves the window for a drawer.
const NARROW: f32 = 900.0;

/// How the side column shows in a window of some width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SideMode {
    /// As wide as the user made it.
    Open,
    /// Folded to the chats' pictures, whatever the user made it.
    Folded,
    /// Out of the window, sliding over it when the rail asks.
    Drawer,
}

impl SideMode {
    /// How the side column shows in a window `width` wide.
    pub(super) fn of(width: f32) -> Self {
        if width >= WIDE {
            Self::Open
        } else if width >= NARROW {
            Self::Folded
        } else {
            Self::Drawer
        }
    }
}

/// The keyboard focus of each edge, which the arrow keys then move, and
/// how the window's width lays the side column out.
pub(super) struct Arrangement {
    side: FocusHandle,
    profile: FocusHandle,
    /// The edge holding the keyboard, as of the last frame.
    focused: Option<Part>,
    /// How the side column showed in the last frame.
    pub(super) mode: SideMode,
    /// Whether the side column's drawer is out, in a narrow window.
    pub(super) drawer: bool,
}

impl Arrangement {
    pub(super) fn new(cx: &mut Context<Root>) -> Self {
        Self {
            side: cx.focus_handle(),
            profile: cx.focus_handle(),
            focused: None,
            mode: SideMode::Open,
            drawer: false,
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
    /// How wide `part` is. A window too narrow for the chat list folds
    /// it; places other than the chats cannot fold, so the side column
    /// shows them at a usual width while the list is folded.
    pub(super) fn width_of(&self, part: Part, cx: &gpui::App) -> f32 {
        let span = self.shared.layout.read(cx).span(part);
        if part != Part::Side {
            return span.size();
        }
        let chats = self.place == Place::Chats && !self.own_shown;
        match (self.list_folded(cx), chats) {
            (true, true) => span.folded_size(),
            (true, false) => PLACE_WIDTH,
            (false, _) => span.size(),
        }
    }

    /// Whether the chat list shows folded: as the user left it, or as a
    /// window too narrow for names folds it. In a drawer it never is.
    fn list_folded(&self, cx: &gpui::App) -> bool {
        match self.arrangement.mode {
            SideMode::Open => self.shared.layout.read(cx).span(Part::Side).is_folded(),
            SideMode::Folded => true,
            SideMode::Drawer => false,
        }
    }

    /// Lays the side column out for a window `width` wide, telling the
    /// chat list whether it is folded.
    pub(super) fn fit_side(&mut self, width: f32, cx: &mut Context<Self>) {
        let mode = SideMode::of(width);
        if mode != SideMode::Drawer {
            self.arrangement.drawer = false;
        }
        self.arrangement.mode = mode;
        let folded = self.list_folded(cx);
        self.chat_list
            .update(cx, |list, cx| list.set_folded(folded, cx));
    }

    /// Answers the rail showing `place`, which was `was`: in a narrow
    /// window it slides the drawer out, or in again when it was out on
    /// the same place.
    pub(super) fn rail_chose(&mut self, place: Place, was: Place) {
        if self.arrangement.mode == SideMode::Drawer {
            self.arrangement.drawer = !(self.arrangement.drawer && was == place);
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
