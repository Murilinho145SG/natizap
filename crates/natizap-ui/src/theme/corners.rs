//! How rounded the interface is. Every corner that belongs to a surface or
//! a control asks the theme for its size here, so one setting changes them
//! all; people's pictures, dots, knobs and other shapes round on purpose
//! stay round.

use gpui::{Pixels, px};

use super::Theme;

/// How rounded surfaces and controls are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerStyle {
    /// Generous corners, and controls that are capsules.
    Round,
    /// Slightly rounded.
    Soft,
    /// Straight, or nearly so.
    Square,
}

/// The most a corner is rounded when soft: past it, large surfaces would
/// look rounder than the controls in them.
const SOFTEST: f32 = 8.0;
/// A straight corner, eased just enough not to look cut.
const EASED: f32 = 2.0;

impl CornerStyle {
    /// Every style, roundest first.
    pub const ALL: [Self; 3] = [Self::Round, Self::Soft, Self::Square];

    /// How the settings name it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Round => "Round",
            Self::Soft => "Soft",
            Self::Square => "Square",
        }
    }
}

impl Theme {
    /// The radius of a corner that is `round` pixels when the interface is
    /// round.
    #[must_use]
    pub fn corner(&self, round: f32) -> Pixels {
        px(match self.corners {
            CornerStyle::Round => round,
            CornerStyle::Soft => (round * 0.6).min(SOFTEST),
            CornerStyle::Square => round.min(EASED),
        })
    }

    /// The radius of what is a capsule, or a circle around an icon, when
    /// the interface is round.
    #[must_use]
    pub fn capsule(&self) -> Pixels {
        // What GPUI rounds fully with: more than any side is long.
        self.corner(9999.0)
    }
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::super::{GRAPHITE, Theme};
    use super::CornerStyle;

    #[test]
    fn each_style_is_straighter_than_the_one_before() {
        for size in [4.0, 8.0, 14.0, 26.0, 9999.0] {
            let [round, soft, square] = CornerStyle::ALL.map(|corners| {
                Theme {
                    corners,
                    ..GRAPHITE
                }
                .corner(size)
            });
            assert_eq!(round, px(size));
            assert!(round > soft && soft > square, "{size}");
        }
    }

    #[test]
    fn a_corner_inside_another_is_never_the_rounder() {
        for corners in CornerStyle::ALL {
            let theme = Theme {
                corners,
                ..GRAPHITE
            };
            assert!(theme.corner(8.0) <= theme.corner(14.0));
            assert!(theme.corner(26.0) <= theme.capsule());
        }
    }
}
