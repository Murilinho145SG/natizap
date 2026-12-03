//! The tree of splits itself: putting a pane in, taking one out, and
//! keeping the tree as flat as it can be.

use super::PaneId;
use super::geometry::{Axis, Edge};

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Node {
    Pane(PaneId),
    Split(Split),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Split {
    pub(super) axis: Axis,
    /// Each part, with its share of the split's length; the shares add up
    /// to one.
    pub(super) parts: Vec<(Node, f32)>,
}

/// The way from the root to `pane`, part by part.
pub(super) fn path_of(node: &Node, pane: PaneId) -> Option<Vec<usize>> {
    match node {
        Node::Pane(found) => (*found == pane).then(Vec::new),
        Node::Split(split) => split
            .parts
            .iter()
            .enumerate()
            .find_map(|(index, (part, _))| {
                let mut path = path_of(part, pane)?;
                path.insert(0, index);
                Some(path)
            }),
    }
}

pub(super) fn collect(node: &Node, panes: &mut Vec<PaneId>) {
    match node {
        Node::Pane(pane) => panes.push(*pane),
        Node::Split(split) => split
            .parts
            .iter()
            .for_each(|(part, _)| collect(part, panes)),
    }
}

/// Puts `pane` on `beside`'s `edge`: beside it in the split it is in
/// when that split runs the same way, in a new split of the two if not.
pub(super) fn insert(node: &mut Node, pane: PaneId, beside: PaneId, edge: Edge) -> bool {
    let axis = edge.axis();
    if *node == Node::Pane(beside) {
        let parts = if edge.before() {
            vec![(Node::Pane(pane), 0.5), (Node::Pane(beside), 0.5)]
        } else {
            vec![(Node::Pane(beside), 0.5), (Node::Pane(pane), 0.5)]
        };
        *node = Node::Split(Split { axis, parts });
        return true;
    }
    let Node::Split(split) = node else {
        return false;
    };
    if split.axis == axis
        && let Some(at) = split
            .parts
            .iter()
            .position(|(part, _)| *part == Node::Pane(beside))
    {
        let half = split.parts[at].1 / 2.0;
        split.parts[at].1 = half;
        let at = if edge.before() { at } else { at + 1 };
        split.parts.insert(at, (Node::Pane(pane), half));
        return true;
    }
    split
        .parts
        .iter_mut()
        .any(|(part, _)| insert(part, pane, beside, edge))
}

pub(super) fn remove_from(node: &mut Node, pane: PaneId) -> bool {
    let Node::Split(split) = node else {
        return false;
    };
    if let Some(at) = split
        .parts
        .iter()
        .position(|(part, _)| *part == Node::Pane(pane))
    {
        let (_, freed) = split.parts.remove(at);
        let kept = 1.0 - freed;
        for (_, share) in &mut split.parts {
            *share = if kept > 0.0 { *share / kept } else { 0.0 };
        }
        return true;
    }
    split
        .parts
        .iter_mut()
        .any(|(part, _)| remove_from(part, pane))
}

/// Folds splits of one part into that part, and a split into its parent
/// when both run the same way.
pub(super) fn tidy(node: &mut Node) {
    let Node::Split(split) = node else {
        return;
    };
    for (part, _) in &mut split.parts {
        tidy(part);
    }
    let axis = split.axis;
    let mut parts = Vec::with_capacity(split.parts.len());
    for (part, share) in split.parts.drain(..) {
        match part {
            Node::Split(inner) if inner.axis == axis => parts.extend(
                inner
                    .parts
                    .into_iter()
                    .map(|(part, inner_share)| (part, share * inner_share)),
            ),
            part => parts.push((part, share)),
        }
    }
    split.parts = parts;
    if split.parts.len() == 1
        && let Some((only, _)) = split.parts.pop()
    {
        *node = only;
    }
}

pub(super) fn swap_in(node: &mut Node, one: PaneId, other: PaneId) {
    match node {
        Node::Pane(pane) if *pane == one => *pane = other,
        Node::Pane(pane) if *pane == other => *pane = one,
        Node::Pane(_) => {}
        Node::Split(split) => {
            for (part, _) in &mut split.parts {
                swap_in(part, one, other);
            }
        }
    }
}
