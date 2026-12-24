//! How the main window opens: as it was left, or always one way.

use gpui::{App, Bounds, Pixels, Size, WindowBounds, px, size};

/// The size of the main window before it was ever seen.
const FIRST: Size<Pixels> = Size {
    width: px(1280.0),
    height: px(800.0),
};
/// The smallest the main window gets.
pub const LEAST_WINDOW: Size<Pixels> = Size {
    width: px(720.0),
    height: px(480.0),
};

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
    /// A size the user typed.
    Custom,
}

impl Startup {
    pub(crate) const ALL: [Self; 5] = [
        Self::AsLeft,
        Self::Maximized,
        Self::FullScreen,
        Self::FirstSize,
        Self::Custom,
    ];

    /// The choice's name in the file.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::AsLeft => "as_left",
            Self::Maximized => "maximized",
            Self::FullScreen => "full_screen",
            Self::FirstSize => "first_size",
            Self::Custom => "custom",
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

/// A window's width and height as the settings and the file hold them.
pub(crate) fn sized((width, height): (f32, f32)) -> Size<Pixels> {
    size(px(width), px(height))
}

/// What the user typed as a width and a height, no smaller than the window
/// gets; none unless both are whole numbers.
pub(crate) fn typed(width: &str, height: &str) -> Option<(f32, f32)> {
    let read = |text: &str, least: Pixels| {
        let pixels = text.trim().parse::<u16>().ok()?;
        Some(f32::from(pixels).max(least.into()))
    };
    Some((
        read(width, LEAST_WINDOW.width)?,
        read(height, LEAST_WINDOW.height)?,
    ))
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

    /// The size the window floats at, or first opens at if never seen.
    pub(crate) fn size(self) -> Size<Pixels> {
        self.floating.map_or(FIRST, sized)
    }

    /// The size and state to open at, as `startup` wants: `custom` is the
    /// size the user typed, and no size goes under the least or, when the
    /// `screen` is known, over it.
    pub(crate) fn opening(
        self,
        startup: Startup,
        custom: Option<(f32, f32)>,
        screen: Option<Size<Pixels>>,
    ) -> (Size<Pixels>, Fill) {
        let left = self.size();
        let (wanted, fill) = match startup {
            Startup::AsLeft => (left, self.fill),
            Startup::Maximized => (left, Fill::Maximized),
            Startup::FullScreen => (left, Fill::FullScreen),
            Startup::FirstSize => (FIRST, Fill::Floating),
            Startup::Custom => (custom.map_or(left, sized), Fill::Floating),
        };
        let fitting = screen.map_or(wanted, |screen| wanted.min(&screen));
        (fitting.max(&LEAST_WINDOW), fill)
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
        let opening = left.opening(Startup::AsLeft, None, None);
        assert_eq!(opening, (size(px(1000.0), px(700.0)), Fill::Maximized));
    }

    #[test]
    fn a_fixed_choice_wins_over_how_it_was_left() {
        let left = Left::default().seen(WindowBounds::Windowed(at(1000.0, 700.0)));
        let fill = |startup| left.opening(startup, None, None).1;
        assert_eq!(fill(Startup::Maximized), Fill::Maximized);
        assert_eq!(fill(Startup::FullScreen), Fill::FullScreen);
        let first = left.opening(Startup::FirstSize, None, None);
        assert_eq!(first, (FIRST, Fill::Floating));
    }

    #[test]
    fn a_typed_size_opens_floating_at_that_size() {
        let left = Left::default().seen(WindowBounds::Maximized(at(1920.0, 1080.0)));
        let opening = left.opening(Startup::Custom, typed("1000", " 640 "), None);
        assert_eq!(opening, (size(px(1000.0), px(640.0)), Fill::Floating));
    }

    #[test]
    fn a_typed_size_is_two_numbers_the_window_can_take() {
        assert_eq!(typed("10", "900"), Some((720.0, 900.0)));
        assert_eq!(typed("wide", "900"), None);
        assert_eq!(typed("1000", ""), None);
        assert_eq!(typed("-1000", "900"), None);
    }

    #[test]
    fn a_window_left_on_a_bigger_screen_fits_this_one() {
        let left = Left::default().seen(WindowBounds::Windowed(at(3000.0, 300.0)));
        let screen = Some(size(px(1366.0), px(768.0)));
        let (opened, _) = left.opening(Startup::AsLeft, None, screen);
        assert_eq!(opened, size(px(1366.0), px(480.0)));
    }
}
