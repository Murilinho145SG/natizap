//! Where something dropped on the chat area lands: in a pane, replacing
//! what it shows, or on one of its edges, splitting it.

use super::{Edge, PaneId, PaneTree, Rect};

/// How far into a pane, as a share of its size, an edge reaches: nearer
/// its border than this, a drop splits the pane.
const EDGE_SHARE: f32 = 0.25;

/// Where a drop lands, and the part of the area it would take.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landing {
    /// The pane dropped on.
    pub pane: PaneId,
    /// The edge split off, or `None` for the pane itself.
    pub edge: Option<Edge>,
    /// What the drop would fill, to show before it is let go.
    pub rect: Rect,
}

impl PaneTree {
    /// Where a drop at `x`, `y` in `area` lands, if on a pane. `moving`
    /// is the pane being dragged, when one is: it lands nowhere on
    /// itself. An edge without the room to split lands on the pane.
    #[must_use]
    pub fn landing(&self, x: f32, y: f32, area: Rect, moving: Option<PaneId>) -> Option<Landing> {
        let tile = self.tiles(area).into_iter().find(|tile| {
            let rect = tile.rect;
            x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
        })?;
        if moving == Some(tile.pane) {
            return None;
        }
        let rect = tile.rect;
        let near = [
            (Edge::Left, (x - rect.x) / rect.width),
            (Edge::Right, (rect.x + rect.width - x) / rect.width),
            (Edge::Top, (y - rect.y) / rect.height),
            (Edge::Bottom, (rect.y + rect.height - y) / rect.height),
        ]
        .into_iter()
        .filter(|(_, share)| *share < EDGE_SHARE)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(edge, _)| edge);
        let fits = |edge: Edge| {
            let mut tried = self.clone();
            match moving {
                Some(pane) => tried.move_pane(pane, tile.pane, edge, area),
                None => tried.split(tile.pane, edge, area).is_some(),
            }
        };
        let edge = near.filter(|edge| fits(*edge));
        Some(Landing {
            pane: tile.pane,
            edge,
            rect: edge.map_or(rect, |edge| half(rect, edge)),
        })
    }
}

/// The half of `rect` on its `edge`.
fn half(rect: Rect, edge: Edge) -> Rect {
    let (width, height) = (rect.width / 2.0, rect.height / 2.0);
    match edge {
        Edge::Left => Rect { width, ..rect },
        Edge::Right => Rect {
            x: rect.x + width,
            width,
            ..rect
        },
        Edge::Top => Rect { height, ..rect },
        Edge::Bottom => Rect {
            y: rect.y + height,
            height,
            ..rect
        },
    }
}
