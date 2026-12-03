//! The tree written as a line of text, to be kept between runs: the pane
//! focused, then the tree, `a[…]` for panes side by side and `d[…]` for
//! panes one over the other, each part followed by its share after `@`,
//! as in `1|a[0@0.5,d[1@0.5,2@0.5]@0.5]`.

use std::fmt;
use std::str::FromStr;

use super::nodes::{Node, Split, collect};
use super::{Axis, PaneId, PaneTree};

impl fmt::Display for PaneTree {
    /// The tree as kept; which pane is maximized is not kept.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}|", self.focused.0)?;
        write_node(&self.root, out)
    }
}

fn write_node(node: &Node, out: &mut fmt::Formatter<'_>) -> fmt::Result {
    match node {
        Node::Pane(pane) => write!(out, "{}", pane.0),
        Node::Split(split) => {
            out.write_str(match split.axis {
                Axis::Across => "a[",
                Axis::Down => "d[",
            })?;
            for (index, (part, share)) in split.parts.iter().enumerate() {
                if index > 0 {
                    out.write_str(",")?;
                }
                write_node(part, out)?;
                write!(out, "@{share}")?;
            }
            out.write_str("]")
        }
    }
}

/// A line that is not a tree as kept.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a tree of panes")]
pub struct NotATree;

impl FromStr for PaneTree {
    type Err = NotATree;

    fn from_str(text: &str) -> Result<Self, NotATree> {
        let (focused, tree) = text.trim().split_once('|').ok_or(NotATree)?;
        let mut reading = Reading { text: tree, at: 0 };
        let root = reading.node()?;
        if reading.at != tree.len() {
            return Err(NotATree);
        }
        let mut panes = Vec::new();
        collect(&root, &mut panes);
        let mut unique = panes.clone();
        unique.sort();
        unique.dedup();
        if unique.len() != panes.len() {
            return Err(NotATree);
        }
        let focused = focused
            .parse()
            .ok()
            .map(PaneId)
            .filter(|focused| panes.contains(focused))
            .unwrap_or(panes[0]);
        let next = unique.last().map_or(0, |last| last.0 + 1);
        Ok(Self {
            root,
            focused,
            maximized: None,
            next,
        })
    }
}

/// Where the reading of a tree's text is.
struct Reading<'a> {
    text: &'a str,
    at: usize,
}

impl Reading<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn node(&mut self) -> Result<Node, NotATree> {
        let axis = if self.rest().starts_with("a[") {
            Axis::Across
        } else if self.rest().starts_with("d[") {
            Axis::Down
        } else {
            return self.number().map(|number| Node::Pane(PaneId(number)));
        };
        self.at += 2;
        let mut parts = Vec::new();
        loop {
            let part = self.node()?;
            self.expect('@')?;
            let share = self.share()?;
            parts.push((part, share));
            if self.rest().starts_with(',') {
                self.at += 1;
            } else {
                self.expect(']')?;
                break;
            }
        }
        if parts.len() < 2 {
            return Err(NotATree);
        }
        // Shares kept by hand or rounded may not add up to one.
        let total: f32 = parts.iter().map(|(_, share)| share).sum();
        for (_, share) in &mut parts {
            *share /= total;
        }
        Ok(Node::Split(Split { axis, parts }))
    }

    fn expect(&mut self, wanted: char) -> Result<(), NotATree> {
        if self.rest().starts_with(wanted) {
            self.at += wanted.len_utf8();
            Ok(())
        } else {
            Err(NotATree)
        }
    }

    fn taken(&mut self, allowed: impl Fn(char) -> bool) -> &str {
        let length = self
            .rest()
            .find(|c: char| !allowed(c))
            .unwrap_or(self.rest().len());
        let start = self.at;
        self.at += length;
        &self.text[start..self.at]
    }

    fn number(&mut self) -> Result<u32, NotATree> {
        self.taken(|c| c.is_ascii_digit())
            .parse()
            .map_err(|_| NotATree)
    }

    fn share(&mut self) -> Result<f32, NotATree> {
        self.taken(|c| c.is_ascii_digit() || c == '.')
            .parse::<f32>()
            .ok()
            .filter(|share| *share > 0.0 && share.is_finite())
            .ok_or(NotATree)
    }
}
