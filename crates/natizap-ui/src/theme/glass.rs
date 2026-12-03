//! The glass material every surface over the window is made of: a faint
//! rim, a sheen along its top edge and a soft shadow. Backdrop blur is left
//! out on purpose: GPUI cannot blur what lies behind an element, and on
//! GNOME not even behind the window.

use gpui::{BoxShadow, Hsla, Styled, px, rgb, rgba};

use super::Theme;

/// How much of what passes under glass shows through it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glass {
    Thin,
    Regular,
    Thick,
    /// Not see-through at all: the surfaces are opaque.
    Solid,
}

impl Glass {
    /// How opaque the glass's fill is.
    fn opacity(self) -> f32 {
        match self {
            Self::Thin => 0.72,
            Self::Regular => 0.9,
            Self::Thick => 0.96,
            Self::Solid => 1.0,
        }
    }
}

/// How high a piece of glass stands over what is under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Height {
    /// Floating: menus, dialogs, the conversation's header and composer.
    Floating,
    /// Resting on what it sits on: bubbles, pills, cards in a list.
    Resting,
}

impl Theme {
    /// Whether the theme draws dark text on light surfaces.
    #[must_use]
    pub fn is_light(&self) -> bool {
        brightness(self.pane) > brightness(self.text)
    }

    /// The fill of glass floating over what scrolls: the panel's colour,
    /// as see-through as the user's [`Glass`], so what passes under it
    /// shows faintly.
    #[must_use]
    pub fn glass_fill(&self) -> Hsla {
        Hsla::from(rgb(self.panel)).opacity(self.glass.opacity())
    }

    /// Styles `element` as glass floating over the window: menus, dialogs,
    /// the conversation's header and composer.
    pub fn glass<E: Styled>(&self, element: E) -> E {
        self.glass_at(element, Height::Floating)
    }

    /// Styles `element` as glass resting on what it sits on: bubbles,
    /// pills and cards among messages, which a long shadow would make
    /// heavy.
    pub fn glass_low<E: Styled>(&self, element: E) -> E {
        self.glass_at(element, Height::Resting)
    }

    fn glass_at<E: Styled>(&self, element: E, height: Height) -> E {
        element
            .border_1()
            .border_color(self.edge)
            .shadow(self.shadows(height))
    }

    /// The sheen along the top edge, and the shadow under the glass; a
    /// light theme's shadows are fainter, as on paper.
    fn shadows(&self, height: Height) -> Vec<BoxShadow> {
        let light = self.is_light();
        let sheen = match (light, height) {
            (true, _) => 0xff_ff_ff_e6,
            (false, Height::Floating) => 0xff_ff_ff_1a,
            (false, Height::Resting) => 0xff_ff_ff_12,
        };
        let shade = |dark: u32, light_alpha: u32| -> Hsla {
            if light {
                rgba(0x14_18_20_00 | light_alpha).into()
            } else {
                rgba(dark).into()
            }
        };
        let mut shadows = vec![BoxShadow::new(px(0.0), px(1.0), rgba(sheen).into()).inset()];
        match height {
            Height::Floating => shadows.extend([
                BoxShadow::new(px(0.0), px(14.0), shade(0x00_00_00_80, 0x1f)).blur_radius(px(34.0)),
                BoxShadow::new(px(0.0), px(2.0), shade(0x00_00_00_4d, 0x0f)).blur_radius(px(6.0)),
            ]),
            Height::Resting => shadows.push(
                BoxShadow::new(px(0.0), px(1.0), shade(0x00_00_00_40, 0x14)).blur_radius(px(3.0)),
            ),
        }
        shadows
    }
}

/// How bright a `0xRRGGBB` colour looks, roughly: green counts most.
fn brightness(color: u32) -> u32 {
    let channel = |shift: u32| (color >> shift) & 0xff;
    2 * channel(16) + 5 * channel(8) + channel(0)
}

#[cfg(test)]
mod tests {
    use crate::theme::{GRAPHITE, LIGHT, NATIVE};

    #[test]
    fn tells_light_themes_from_dark_ones() {
        assert!(!GRAPHITE.is_light());
        assert!(LIGHT.is_light());
        let light = NATIVE
            .iter()
            .filter(|(_, theme)| theme.is_light())
            .map(|(name, _)| *name)
            .collect::<Vec<_>>();
        assert_eq!(
            light,
            [
                "Light",
                "Catppuccin Latte",
                "GitHub Light",
                "Gruvbox Light",
                "Rosé Pine Dawn",
                "Solarized Light"
            ]
        );
    }
}
