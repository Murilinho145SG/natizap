//! Resizing a part of the window by dragging its edge: the handle on the
//! edge, and the rules a part's size follows as it is dragged.

use gpui::prelude::*;
use gpui::{
    App, Context, Div, Empty, Pixels, Point, Render, SharedString, Stateful, Window, div, px, rgb,
};

use crate::theme::Theme;

/// A resize handle being dragged, naming which: what listens for its
/// moves (`on_drag_move::<Resizing>`) tells handles apart by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resizing(pub &'static str);

/// Which way a handle drags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeAxis {
    /// Left and right: a handle between parts side by side.
    Across,
    /// Up and down: a handle between parts one over the other.
    Along,
}

/// What a handle is doing, which its pill shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleState {
    /// Left alone: only the gap shows, and the pill when pointed at.
    Idle,
    /// Holding the keyboard, so the arrow keys move it: the pill shows.
    Focused,
    /// Being dragged: the pill shows in the accent colour.
    Dragged,
}

/// How thick a handle is: the gap between the parts it sits in.
pub const HANDLE_THICKNESS: f32 = 8.0;

/// The handle `id` names, dragging `axis` and carrying `drag`, which what
/// listens for its moves (`on_drag_move`) reads; its pill shows its
/// `state`. It fills the gap it is put in; a double click on it, and the
/// keys, are its caller's to handle.
pub fn resize_handle<T: 'static>(
    id: impl Into<SharedString>,
    drag: T,
    axis: ResizeAxis,
    state: HandleState,
    theme: Theme,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let group = SharedString::from(format!("resize-{id}"));
    let pill = div().rounded_full().bg(theme.edge);
    let pill = match axis {
        ResizeAxis::Across => pill.w(px(4.0)).h(px(44.0)),
        ResizeAxis::Along => pill.w(px(44.0)).h(px(4.0)),
    };
    let handle = div()
        .id(id)
        .group(group.clone())
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .on_drag(drag, |_, _: Point<Pixels>, _, cx: &mut App| {
            cx.new(|_| Unseen)
        })
        .child(match state {
            HandleState::Dragged => pill.bg(rgb(theme.accent)),
            HandleState::Focused => pill,
            HandleState::Idle => pill.invisible().group_hover(group, Styled::visible),
        });
    match axis {
        ResizeAxis::Across => handle.w(px(HANDLE_THICKNESS)).h_full().cursor_col_resize(),
        ResizeAxis::Along => handle.h(px(HANDLE_THICKNESS)).w_full().cursor_row_resize(),
    }
}

/// What follows the pointer while a handle is dragged: nothing, the part
/// itself shows the drag.
struct Unseen;

impl Render for Unseen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// The size of a part the user resizes, kept between `least` and `most`.
/// Dragged below `fold_below` it folds to `folded`, as the chat list folds
/// to a column of pictures; a double click on its handle folds it or opens
/// it again to its last size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    size: f32,
    /// The size it opens to again when unfolded.
    open: f32,
    least: f32,
    most: f32,
    fold_below: f32,
    folded: f32,
}

impl Span {
    /// A part `size` big, kept between `least` and `most`; with no fold,
    /// give a `fold_below` of zero.
    #[must_use]
    pub const fn new(size: f32, least: f32, most: f32, fold_below: f32, folded: f32) -> Self {
        Self {
            size,
            open: size,
            least,
            most,
            fold_below,
            folded,
        }
    }

    /// How big the part is.
    #[must_use]
    pub fn size(&self) -> f32 {
        self.size
    }

    /// The size the part opens to: its size, or the one it had before it
    /// was folded.
    #[must_use]
    pub fn open_size(&self) -> f32 {
        self.open
    }

    /// How big the part is folded.
    #[must_use]
    pub fn folded_size(&self) -> f32 {
        self.folded
    }

    /// Whether the part is folded.
    #[must_use]
    pub fn is_folded(&self) -> bool {
        self.fold_below > 0.0 && self.size <= self.folded
    }

    /// Sizes the part as a drag to `wanted` asks: folded below the fold,
    /// held between its bounds otherwise.
    pub fn drag_to(&mut self, wanted: f32) {
        if self.fold_below > 0.0 && wanted < self.fold_below {
            self.size = self.folded;
        } else {
            self.size = wanted.clamp(self.least, self.most);
            self.open = self.size;
        }
    }

    /// Grows the part by `delta`, or shrinks it, as the arrow keys do.
    pub fn nudge(&mut self, delta: f32) {
        let from = if self.is_folded() {
            self.least
        } else {
            self.size
        };
        self.drag_to(from + delta);
    }

    /// Folds the part, or opens it again to its last size.
    pub fn toggle(&mut self) {
        if self.fold_below <= 0.0 {
            return;
        }
        self.size = if self.is_folded() {
            self.open
        } else {
            self.folded
        };
    }
}

/// A row of two parts split by a handle, for the gallery to show.
pub(crate) fn resize_demo(theme: Theme) -> Div {
    let part = || {
        div()
            .flex_1()
            .h(px(80.0))
            .rounded(theme.corner(12.0))
            .bg(rgb(theme.raised))
    };
    div()
        .w(px(360.0))
        .flex()
        .child(part())
        .child(
            resize_handle(
                "gallery-handle",
                Resizing("gallery-handle"),
                ResizeAxis::Across,
                HandleState::Idle,
                theme,
            )
            .h(px(80.0)),
        )
        .child(part())
}

#[cfg(test)]
mod tests {
    use super::Span;

    fn list() -> Span {
        Span::new(380.0, 280.0, 480.0, 200.0, 72.0)
    }

    #[test]
    fn keeps_a_dragged_size_within_its_bounds() {
        let mut span = list();
        span.drag_to(900.0);
        assert!((span.size() - 480.0).abs() < f32::EPSILON);
        span.drag_to(240.0);
        assert!((span.size() - 280.0).abs() < f32::EPSILON);
        assert!(!span.is_folded());
    }

    #[test]
    fn folds_below_the_fold_and_opens_again_to_its_last_size() {
        let mut span = list();
        span.drag_to(420.0);
        span.drag_to(150.0);
        assert!(span.is_folded());
        assert!((span.size() - 72.0).abs() < f32::EPSILON);
        span.toggle();
        assert!((span.size() - 420.0).abs() < f32::EPSILON);
        span.toggle();
        assert!(span.is_folded());
    }

    #[test]
    fn a_part_without_a_fold_never_folds() {
        let mut span = Span::new(400.0, 320.0, 480.0, 0.0, 0.0);
        span.drag_to(10.0);
        assert!((span.size() - 320.0).abs() < f32::EPSILON);
        span.toggle();
        assert!(!span.is_folded());
    }

    #[test]
    fn the_arrows_open_a_folded_part_from_its_least() {
        let mut span = list();
        span.toggle();
        span.nudge(16.0);
        assert!((span.size() - 296.0).abs() < f32::EPSILON);
    }
}
