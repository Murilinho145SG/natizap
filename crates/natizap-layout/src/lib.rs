//! How the window's parts are sized: the sizes the user drags their
//! edges to, kept between runs in `layout.conf`, for every account alike,
//! and the panes the chat area is split into.

mod panes;

pub use panes::{
    Axis, Edge, GUTTER, Gutter, GutterId, LEAST_PANE, Landing, PaneId, PaneTree, Rect, Tile,
};

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use gpui::{App, AppContext as _};
use natizap_ui::Span;

/// A part of the window the user resizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The side column: the chat list, or the place the rail shows. It
    /// folds to a column of pictures.
    Side,
    /// A profile open beside the conversation.
    Profile,
}

impl Part {
    const ALL: [Self; 2] = [Self::Side, Self::Profile];

    /// The part's name in the file.
    fn key(self) -> &'static str {
        match self {
            Self::Side => "side",
            Self::Profile => "profile",
        }
    }

    /// How big the part is before the user resizes it, and its bounds.
    fn first(self) -> Span {
        match self {
            Self::Side => Span::new(380.0, LEAST_SIDE, 480.0, 200.0, 72.0),
            Self::Profile => Span::new(380.0, 320.0, 480.0, 0.0, 0.0),
        }
    }
}

/// The narrowest the side column opens: the chat list's filter chips
/// fit side by side, in English and in Portuguese.
const LEAST_SIDE: f32 = 330.0;

/// The sizes of the window's parts, and the one being resized.
#[derive(Debug)]
pub struct Layout {
    path: PathBuf,
    side: Span,
    profile: Span,
    /// The part whose edge is being dragged, if one is.
    resizing: Option<Part>,
}

impl Layout {
    /// The sizes kept in the file at `path`, or the first ones when it
    /// holds none or cannot be read.
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!(%error, "could not read the window's layout");
                }
                String::new()
            }
        };
        let mut layout = Self {
            path,
            side: Part::Side.first(),
            profile: Part::Profile.first(),
            resizing: None,
        };
        layout.parse(&text);
        layout
    }

    /// How `part` is sized.
    #[must_use]
    pub fn span(&self, part: Part) -> Span {
        match part {
            Part::Side => self.side,
            Part::Profile => self.profile,
        }
    }

    fn span_mut(&mut self, part: Part) -> &mut Span {
        match part {
            Part::Side => &mut self.side,
            Part::Profile => &mut self.profile,
        }
    }

    /// The part whose edge is being dragged, if one is.
    #[must_use]
    pub fn resizing(&self) -> Option<Part> {
        self.resizing
    }

    /// Sizes `part` as its edge, being dragged, asks.
    pub fn drag(&mut self, part: Part, wanted: f32) {
        self.span_mut(part).drag_to(wanted);
        self.resizing = Some(part);
    }

    /// Ends a drag, keeping the size it left; whether one was under way.
    pub fn settle(&mut self, cx: &App) -> bool {
        let dragged = self.resizing.take().is_some();
        if dragged {
            self.keep(cx);
        }
        dragged
    }

    /// Grows `part` by `delta`, or shrinks it, as the arrow keys do.
    pub fn nudge(&mut self, part: Part, delta: f32, cx: &App) {
        self.span_mut(part).nudge(delta);
        self.keep(cx);
    }

    /// Folds `part`, or opens it again to its last size.
    pub fn toggle(&mut self, part: Part, cx: &App) {
        self.span_mut(part).toggle();
        self.keep(cx);
    }

    /// Writes the sizes to the file, off the UI thread.
    fn keep(&self, cx: &App) {
        let (path, text) = (self.path.clone(), self.format());
        cx.background_spawn(async move {
            if let Err(error) = std::fs::write(&path, text) {
                tracing::warn!(%error, "could not keep the window's layout");
            }
        })
        .detach();
    }

    /// The file's `text`. Unknown lines, such as ones a newer version
    /// wrote, are skipped, and missing ones keep the first sizes.
    fn parse(&mut self, text: &str) {
        let value = |key: &str| {
            text.lines()
                .filter_map(|line| line.split_once('='))
                .find(|(found, _)| found.trim() == key)
                .map(|(_, value)| value.trim())
        };
        for part in Part::ALL {
            let span = self.span_mut(part);
            if let Some(size) = value(part.key()).and_then(|size| size.parse::<f32>().ok()) {
                span.drag_to(size);
            }
            if value(&format!("{}_folded", part.key())) == Some("true") {
                span.toggle();
            }
        }
    }

    fn format(&self) -> String {
        let mut text = String::new();
        for part in Part::ALL {
            let span = self.span(part);
            // Writing to a String cannot fail.
            let _ = writeln!(text, "{}={}", part.key(), span.open_size());
            if span.is_folded() {
                let _ = writeln!(text, "{}_folded=true", part.key());
            }
        }
        text
    }

    /// Where the file is, in `data_dir`.
    #[must_use]
    pub fn path_in(data_dir: &Path) -> PathBuf {
        data_dir.join("layout.conf")
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, Part};

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    /// A file of its own for test `name`, in a folder made for it.
    fn scratch(name: &str) -> std::io::Result<std::path::PathBuf> {
        let dir =
            std::env::temp_dir().join(format!("natizap-layout-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        Ok(Layout::path_in(&dir))
    }

    #[test]
    fn reads_back_the_sizes_it_wrote() -> std::io::Result<()> {
        let path = scratch("round-trip")?;
        let mut layout = Layout::new(path.clone());
        layout.drag(Part::Side, 420.0);
        layout.drag(Part::Side, 120.0);
        layout.drag(Part::Profile, 350.0);
        std::fs::write(&path, layout.format())?;

        let read = Layout::new(path);
        assert!(read.span(Part::Side).is_folded());
        assert!(close(read.span(Part::Side).open_size(), 420.0));
        assert!(close(read.span(Part::Profile).size(), 350.0));
        Ok(())
    }

    #[test]
    fn keeps_sizes_from_the_file_within_their_bounds() -> std::io::Result<()> {
        let path = scratch("bounds")?;
        std::fs::write(&path, "side=9000\nprofile=nonsense\nwhat=1\n")?;
        let read = Layout::new(path);
        assert!(close(read.span(Part::Side).size(), 480.0));
        assert!(close(read.span(Part::Profile).size(), 380.0));
        Ok(())
    }
}
