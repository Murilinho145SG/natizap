//! Where the parts of a split go: lengths along a split's axis, and the
//! least each part can be.

use super::nodes::{Node, Split};
use super::{Gutter, GutterId, Tile};

/// The side of a pane another one is put on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    pub(super) fn axis(self) -> Axis {
        match self {
            Self::Left | Self::Right => Axis::Across,
            Self::Top | Self::Bottom => Axis::Down,
        }
    }

    /// Whether the pane put on this side goes before the one it is put
    /// against.
    pub(super) fn before(self) -> bool {
        matches!(self, Self::Left | Self::Top)
    }
}

/// A rectangle in the chat area, from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    /// A rectangle `width` by `height` at the area's corner.
    #[must_use]
    pub const fn sized(width: f32, height: f32) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width,
            height,
        }
    }

    pub(super) fn length(&self, axis: Axis) -> f32 {
        match axis {
            Axis::Across => self.width,
            Axis::Down => self.height,
        }
    }

    pub(super) fn start(&self, axis: Axis) -> f32 {
        match axis {
            Axis::Across => self.x,
            Axis::Down => self.y,
        }
    }

    /// The part of this rectangle from `start` along `axis`, `length` long.
    pub(super) fn slice(&self, axis: Axis, start: f32, length: f32) -> Self {
        match axis {
            Axis::Across => Self {
                x: start,
                width: length,
                ..*self
            },
            Axis::Down => Self {
                y: start,
                height: length,
                ..*self
            },
        }
    }
}

/// The narrowest a pane gets, and the shortest: a conversation still
/// reads in it.
pub const LEAST_PANE: (f32, f32) = (360.0, 280.0);
/// The gap between two panes, where the handle resizing them sits.
pub const GUTTER: f32 = 8.0;

/// Which way a split lays its parts out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Side by side, left to right.
    Across,
    /// One over the other, top to bottom.
    Down,
}

impl Axis {
    pub(super) fn least(self) -> f32 {
        match self {
            Self::Across => LEAST_PANE.0,
            Self::Down => LEAST_PANE.1,
        }
    }
}

/// `n` as a length's factor: a count of parts, never near `u16::MAX`.
pub(super) fn count(n: usize) -> f32 {
    u16::try_from(n).map_or(f32::from(u16::MAX), f32::from)
}

/// The least `node` can be along `axis`.
pub(super) fn least(node: &Node, axis: Axis) -> f32 {
    match node {
        Node::Pane(_) => axis.least(),
        Node::Split(split) if split.axis == axis => {
            split
                .parts
                .iter()
                .map(|(part, _)| least(part, axis))
                .sum::<f32>()
                + GUTTER * count(split.parts.len() - 1)
        }
        Node::Split(split) => split
            .parts
            .iter()
            .map(|(part, _)| least(part, axis))
            .fold(0.0, f32::max),
    }
}

/// Lays `node` out in `rect`, noting its panes and the gaps between.
pub(super) fn lay_out(
    node: &Node,
    rect: Rect,
    tiles: &mut Vec<Tile>,
    gutters: &mut Vec<Gutter>,
    path: &mut Vec<usize>,
) {
    let split = match node {
        Node::Pane(pane) => {
            tiles.push(Tile { pane: *pane, rect });
            return;
        }
        Node::Split(split) => split,
    };
    let axis = split.axis;
    let room = (rect.length(axis) - GUTTER * count(split.parts.len() - 1)).max(0.0);
    let mut at = rect.start(axis);
    for (index, (part, share)) in split.parts.iter().enumerate() {
        let length = room * share;
        path.push(index);
        lay_out(part, rect.slice(axis, at, length), tiles, gutters, path);
        path.pop();
        at += length;
        if index + 1 < split.parts.len() {
            gutters.push(Gutter {
                id: GutterId {
                    path: path.clone(),
                    index,
                },
                axis,
                rect: rect.slice(axis, at, GUTTER),
            });
            at += GUTTER;
        }
    }
}

/// The split at `path`, and where it lies in `area`.
pub(super) fn split_at<'a>(
    node: &'a mut Node,
    path: &[usize],
    area: Rect,
) -> Option<(&'a mut Split, Rect)> {
    let Node::Split(split) = node else {
        return None;
    };
    let Some((&first, rest)) = path.split_first() else {
        return Some((split, area));
    };
    let axis = split.axis;
    let room = (area.length(axis) - GUTTER * count(split.parts.len() - 1)).max(0.0);
    let before: f32 = split
        .parts
        .get(..first)?
        .iter()
        .map(|(_, share)| share)
        .sum();
    let start = area.start(axis) + before * room + GUTTER * count(first);
    let (part, share) = split.parts.get_mut(first)?;
    let inner = area.slice(axis, start, room * *share);
    split_at(part, rest, inner)
}
