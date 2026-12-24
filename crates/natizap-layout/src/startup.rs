//! How the main window opens: as it was left, or always one way.

use gpui::{App, Bounds, Pixels, Size, WindowBounds, px, size};

/// How the user wants the main window to open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Startup {
    /// The size it was left at, maximized or full screen if it was.
    #[default]
    AsLeft,
    /// Filling the desktop's work area.
    Maximized,
    /// Filling the whole screen.
    FullScreen,
    /// The size natizap first opens at.
    FirstSize,
}

impl Startup {
    pub(crate) const ALL: [Self; 4] = [
        Self::AsLeft,
        Self::Maximized,
        Self::FullScreen,
        Self::FirstSize,
    ];

    /// The choice's name in the file.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::AsLeft => "as_left",
            Self::Maximized => "maximized",
            Self::FullScreen => "full_screen",
            Self::FirstSize => "first_size",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|startup| startup.key() == key)
    }
}

/// How much of the screen the window takes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Fill {
    #[default]
    Floating,
    Maximized,
    FullScreen,
}

impl Fill {
    /// The state's name in the file.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Floating => "floating",
            Self::Maximized => "maximized",
            Self::FullScreen => "full_screen",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Self> {
        [Self::Floating, Self::Maximized, Self::FullScreen]
            .into_iter()
            .find(|fill| fill.key() == key)
    }
}

/// The main window as it was last seen.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Left {
    /// Its width and height while floating, once known: also the size it
    /// goes back to from maximized.
    pub(crate) floating: Option<(f32, f32)>,
    pub(crate) fill: Fill,
}

impl Left {
    /// The window seen at `bounds`.
    pub(crate) fn seen(self, bounds: WindowBounds) -> Self {
        // Maximized, X11 reports the screen's size as the window's own, so
        // the floating size is only learnt while it floats.
        match bounds {
            WindowBounds::Windowed(bounds) => Self {
                floating: Some((bounds.size.width.into(), bounds.size.height.into())),
                fill: Fill::Floating,
            },
            WindowBounds::Maximized(_) => Self {
                fill: Fill::Maximized,
                ..self
            },
            WindowBounds::Fullscreen(_) => Self {
                fill: Fill::FullScreen,
                ..self
            },
        }
    }

    /// The size and state to open at, as `startup` wants: `first` is the
    /// size of a window never seen, and no size goes under `least` or, when
    /// the `screen` is known, over it.
    pub(crate) fn opening(
        self,
        startup: Startup,
        first: Size<Pixels>,
        least: Size<Pixels>,
        screen: Option<Size<Pixels>>,
    ) -> (Size<Pixels>, Fill) {
        let left = self
            .floating
            .map_or(first, |(width, height)| size(px(width), px(height)));
        let (wanted, fill) = match startup {
            Startup::AsLeft => (left, self.fill),
            Startup::Maximized => (left, Fill::Maximized),
            Startup::FullScreen => (left, Fill::FullScreen),
            Startup::FirstSize => (first, Fill::Floating),
        };
        let fitting = screen.map_or(wanted, |screen| wanted.min(&screen));
        (fitting.max(&least), fill)
    }
}

/// Where a window of `size`, filling the screen as `fill` says, opens:
/// centered, since the screen it was on may be gone.
pub(crate) fn bounds(size: Size<Pixels>, fill: Fill, cx: &App) -> WindowBounds {
    let centered = Bounds::centered(None, size, cx);
    match fill {
        Fill::Floating => WindowBounds::Windowed(centered),
        Fill::Maximized => WindowBounds::Maximized(centered),
        Fill::FullScreen => WindowBounds::Fullscreen(centered),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Size<Pixels> = Size {
        width: px(1280.0),
        height: px(800.0),
    };
    const LEAST: Size<Pixels> = Size {
        width: px(720.0),
        height: px(480.0),
    };

    fn at(width: f32, height: f32) -> Bounds<Pixels> {
        Bounds {
            size: size(px(width), px(height)),
            ..Bounds::default()
        }
    }

    #[test]
    fn a_maximized_window_remembers_the_size_it_floats_at() {
        let left = Left::default()
            .seen(WindowBounds::Windowed(at(1000.0, 700.0)))
            .seen(WindowBounds::Maximized(at(1920.0, 1080.0)));
        let opening = left.opening(Startup::AsLeft, FIRST, LEAST, None);
        assert_eq!(opening, (size(px(1000.0), px(700.0)), Fill::Maximized));
    }

    #[test]
    fn a_fixed_choice_wins_over_how_it_was_left() {
        let left = Left::default().seen(WindowBounds::Windowed(at(1000.0, 700.0)));
        let fill = |startup| left.opening(startup, FIRST, LEAST, None).1;
        assert_eq!(fill(Startup::Maximized), Fill::Maximized);
        assert_eq!(fill(Startup::FullScreen), Fill::FullScreen);
        let first = left.opening(Startup::FirstSize, FIRST, LEAST, None);
        assert_eq!(first, (FIRST, Fill::Floating));
    }

    #[test]
    fn a_window_left_on_a_bigger_screen_fits_this_one() {
        let left = Left::default().seen(WindowBounds::Windowed(at(3000.0, 300.0)));
        let screen = Some(size(px(1366.0), px(768.0)));
        let (opened, _) = left.opening(Startup::AsLeft, FIRST, LEAST, screen);
        assert_eq!(opened, size(px(1366.0), px(480.0)));
    }
}
