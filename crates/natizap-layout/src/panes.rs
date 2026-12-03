//! The chat area split into panes, as an editor splits its own: a tree
//! of rows and columns, each split as the user dragged it, with one pane
//! holding the keyboard. Pure geometry: it says where each pane and each
//! gutter between them goes in an area of a given size.

/// A pane of the chat area, by its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PaneId(pub u32);

mod geometry;
mod landing;
mod nodes;
mod text;

pub use geometry::{Axis, Edge, GUTTER, LEAST_PANE, Rect};
use geometry::{count, lay_out, least, split_at};
pub use landing::Landing;
use nodes::{Node, collect, insert, path_of, remove_from, swap_in, tidy};
pub use text::NotATree;

/// Where a pane goes in the area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tile {
    pub pane: PaneId,
    pub rect: Rect,
}

/// A gap between two parts of a split, which drags to resize them.
#[derive(Debug, Clone, PartialEq)]
pub struct Gutter {
    /// Which gap it is, for [`PaneTree::drag_gutter`].
    pub id: GutterId,
    /// Which way it drags: across for parts side by side.
    pub axis: Axis,
    pub rect: Rect,
}

/// A gap between parts `index` and `index + 1` of the split at `path`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GutterId {
    path: Vec<usize>,
    index: usize,
}

/// The chat area's panes.
#[derive(Debug, Clone, PartialEq)]
pub struct PaneTree {
    root: Node,
    focused: PaneId,
    /// The pane filling the area on its own for now, if one is.
    maximized: Option<PaneId>,
    next: u32,
}

impl Default for PaneTree {
    fn default() -> Self {
        Self::new()
    }
}

impl PaneTree {
    /// One pane, filling the area.
    #[must_use]
    pub fn new() -> Self {
        Self {
            root: Node::Pane(PaneId(0)),
            focused: PaneId(0),
            maximized: None,
            next: 1,
        }
    }

    /// Every pane, in reading order: left to right, top to bottom.
    #[must_use]
    pub fn panes(&self) -> Vec<PaneId> {
        let mut panes = Vec::new();
        collect(&self.root, &mut panes);
        panes
    }

    /// Whether the area holds more than one pane.
    #[must_use]
    pub fn is_split(&self) -> bool {
        matches!(self.root, Node::Split(_))
    }

    /// The pane holding the keyboard.
    #[must_use]
    pub fn focused(&self) -> PaneId {
        self.focused
    }

    /// Gives `pane` the keyboard; whether it is one of the panes.
    pub fn focus(&mut self, pane: PaneId) -> bool {
        let known = self.panes().contains(&pane);
        if known {
            self.focused = pane;
        }
        known
    }

    /// The pane filling the area on its own for now, if one is.
    #[must_use]
    pub fn maximized(&self) -> Option<PaneId> {
        self.maximized
    }

    /// Lets `pane` fill the area on its own, or gives the others their
    /// room back when it already does.
    pub fn toggle_maximized(&mut self, pane: PaneId) {
        self.maximized = if self.maximized == Some(pane) || !self.panes().contains(&pane) {
            None
        } else {
            self.focused = pane;
            Some(pane)
        };
    }

    /// Splits a new pane off `beside`, on its `edge`, and gives it the
    /// keyboard; `None` when `beside`, in an area this size, has no room
    /// for two.
    pub fn split(&mut self, beside: PaneId, edge: Edge, area: Rect) -> Option<PaneId> {
        let pane = PaneId(self.next);
        self.place(pane, beside, edge, area)?;
        self.next += 1;
        self.focused = pane;
        self.maximized = None;
        Some(pane)
    }

    /// Moves `pane` to `onto`'s `edge`; whether it moved.
    pub fn move_pane(&mut self, pane: PaneId, onto: PaneId, edge: Edge, area: Rect) -> bool {
        if pane == onto {
            return false;
        }
        let mut moved = self.clone();
        if !moved.remove(pane) || moved.place(pane, onto, edge, area).is_none() {
            return false;
        }
        moved.focused = pane;
        moved.maximized = None;
        *self = moved;
        true
    }

    /// Swaps where two panes are.
    pub fn swap(&mut self, one: PaneId, other: PaneId) {
        swap_in(&mut self.root, one, other);
    }

    /// Closes `pane`, its room going to its neighbours; whether it
    /// closed. The last pane never does.
    pub fn close(&mut self, pane: PaneId) -> bool {
        let order = self.panes();
        if order.len() < 2 || !self.remove(pane) {
            return false;
        }
        if self.maximized == Some(pane) {
            self.maximized = None;
        }
        if self.focused == pane {
            let at = order.iter().position(|known| *known == pane).unwrap_or(0);
            let left = self.panes();
            self.focused = left[at.saturating_sub(1).min(left.len() - 1)];
        }
        true
    }

    /// Where each pane goes in `area`; the maximized pane alone fills it.
    #[must_use]
    pub fn tiles(&self, area: Rect) -> Vec<Tile> {
        if let Some(pane) = self.maximized {
            return vec![Tile { pane, rect: area }];
        }
        let mut tiles = Vec::new();
        lay_out(
            &self.root,
            area,
            &mut tiles,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        tiles
    }

    /// The gaps between panes in `area`, each a handle resizing them.
    #[must_use]
    pub fn gutters(&self, area: Rect) -> Vec<Gutter> {
        if self.maximized.is_some() {
            return Vec::new();
        }
        let mut gutters = Vec::new();
        lay_out(
            &self.root,
            area,
            &mut Vec::new(),
            &mut gutters,
            &mut Vec::new(),
        );
        gutters
    }

    /// Moves `gutter` to `to`, a distance along its axis from `area`'s
    /// corner, keeping every pane at least as big as a pane gets.
    pub fn drag_gutter(&mut self, gutter: &GutterId, to: f32, area: Rect) {
        let Some((split, rect)) = split_at(&mut self.root, &gutter.path, area) else {
            return;
        };
        let index = gutter.index;
        if index + 1 >= split.parts.len() {
            return;
        }
        let axis = split.axis;
        let room = rect.length(axis) - GUTTER * count(split.parts.len() - 1);
        if room <= 0.0 {
            return;
        }
        let before: f32 = split.parts[..index].iter().map(|(_, share)| share).sum();
        let start = rect.start(axis) + before * room + GUTTER * count(index);
        let pair = split.parts[index].1 + split.parts[index + 1].1;
        let (least_one, least_other) = (
            least(&split.parts[index].0, axis) / room,
            least(&split.parts[index + 1].0, axis) / room,
        );
        let wanted = (to - start - GUTTER / 2.0) / room;
        let share = if least_one + least_other > pair {
            pair / 2.0
        } else {
            wanted.clamp(least_one, pair - least_other)
        };
        split.parts[index].1 = share;
        split.parts[index + 1].1 = pair - share;
    }

    /// Gives every part of the split `gutter` is in an even share.
    pub fn even(&mut self, gutter: &GutterId) {
        if let Some((split, _)) = split_at(&mut self.root, &gutter.path, Rect::sized(0.0, 0.0)) {
            let share = 1.0 / count(split.parts.len());
            for (_, part) in &mut split.parts {
                *part = share;
            }
        }
    }

    /// Puts `pane` on `beside`'s `edge`: halving `beside`'s room when it
    /// holds two, else evening out the split it is in when that split,
    /// running the same way, holds one more.
    fn place(&mut self, pane: PaneId, beside: PaneId, edge: Edge, area: Rect) -> Option<()> {
        let axis = edge.axis();
        let room = self
            .tiles_unmaximized(area)
            .into_iter()
            .find(|tile| tile.pane == beside)?
            .rect
            .length(axis);
        if room >= 2.0 * axis.least() + GUTTER {
            return insert(&mut self.root, pane, beside, edge).then_some(());
        }
        let mut path = path_of(&self.root, beside)?;
        path.pop()?;
        let (split, rect) = split_at(&mut self.root, &path, area)?;
        let needed = least(&Node::Split(split.clone()), axis) + axis.least() + GUTTER;
        if split.axis != axis || rect.length(axis) < needed {
            return None;
        }
        let at = split
            .parts
            .iter()
            .position(|(part, _)| *part == Node::Pane(beside))?;
        let at = if edge.before() { at } else { at + 1 };
        split.parts.insert(at, (Node::Pane(pane), 0.0));
        let share = 1.0 / count(split.parts.len());
        for (_, part) in &mut split.parts {
            *part = share;
        }
        Some(())
    }

    fn tiles_unmaximized(&self, area: Rect) -> Vec<Tile> {
        let mut tiles = Vec::new();
        lay_out(
            &self.root,
            area,
            &mut tiles,
            &mut Vec::new(),
            &mut Vec::new(),
        );
        tiles
    }

    /// Takes `pane` out of the tree, folding splits left with one part.
    fn remove(&mut self, pane: PaneId) -> bool {
        let removed = remove_from(&mut self.root, pane);
        tidy(&mut self.root);
        removed
    }
}

#[cfg(test)]
mod tests;
