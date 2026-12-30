//! The colour of a read message's ticks, told apart from a delivered
//! one's in every theme, the user's own too.

use super::Theme;

/// The blue WhatsApp marks read messages with, for dark and light bubbles.
const BLUES: [u32; 2] = [0x3f_c4_ff, 0x00_6f_d6];
/// How far from the muted ticks the colour must be to be told at a glance,
/// as a distance in Oklab, where 1 is black to white.
const APART: f32 = 0.14;
/// The least contrast with the bubble, WCAG's for icons.
const READS: f32 = 3.0;

impl Theme {
    /// The colour of the ticks of a message that was read: the theme's
    /// [`Theme::mint`] when it stands apart from [`Theme::muted`], the
    /// colour of the ticks of one only delivered, or else WhatsApp's blue
    /// or the accent. With none far enough, the farthest that reads.
    #[must_use]
    pub fn read_mark(&self) -> u32 {
        let [dark, light] = BLUES;
        let blue = if self.is_light() { light } else { dark };
        let apart = |color: u32| distance(color, self.muted);
        let mut readable: Vec<u32> = [self.mint, blue, self.accent]
            .into_iter()
            .filter(|color| contrast(*color, self.outgoing) >= READS)
            .collect();
        if let Some(first) = readable.iter().find(|color| apart(**color) >= APART) {
            return *first;
        }
        readable.sort_by(|a, b| apart(*a).total_cmp(&apart(*b)));
        readable.last().copied().unwrap_or(self.text)
    }
}

/// A `0xRRGGBB` colour's red, green and blue, as light rather than as
/// encoded for a screen.
fn linear(color: u32) -> [f32; 3] {
    let [_, red, green, blue] = color.to_be_bytes();
    [red, green, blue].map(|channel| {
        let value = f32::from(channel) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// WCAG's contrast between two colours, 1 to 21.
fn contrast(a: u32, b: u32) -> f32 {
    let [a, b] = [a, b].map(|color| {
        let [red, green, blue] = linear(color);
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    });
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// How different two colours look: their distance in Oklab, whose
/// matrices these are.
fn distance(a: u32, b: u32) -> f32 {
    let [a, b] = [a, b].map(|color| {
        let [red, green, blue] = linear(color);
        let long = (0.412_22 * red + 0.536_33 * green + 0.051_45 * blue).cbrt();
        let medium = (0.211_90 * red + 0.680_70 * green + 0.107_40 * blue).cbrt();
        let short = (0.088_30 * red + 0.281_72 * green + 0.629_98 * blue).cbrt();
        [
            0.210_45 * long + 0.793_62 * medium - 0.004_07 * short,
            1.978_00 * long - 2.428_59 * medium + 0.450_59 * short,
            0.025_90 * long + 0.782_77 * medium - 0.808_68 * short,
        ]
    });
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f32>()
        .sqrt()
}

#[cfg(test)]
mod tests {
    use super::super::{GRAPHITE, NATIVE};
    use super::*;

    #[test]
    fn read_ticks_stand_apart_in_every_native_theme() {
        for (name, theme) in NATIVE {
            let read = theme.read_mark();
            let apart = distance(read, theme.muted);
            assert!(apart >= 0.12, "{name}: {apart} from the delivered ticks");
            let contrast = contrast(read, theme.outgoing);
            assert!(contrast >= READS, "{name}: {contrast} on the bubble");
        }
    }

    #[test]
    fn a_theme_whose_own_colours_blend_in_still_tells_them_apart() {
        let grey = Theme {
            mint: GRAPHITE.muted,
            accent: GRAPHITE.muted,
            ..GRAPHITE
        };
        assert!(distance(grey.read_mark(), grey.muted) >= APART);
    }
}
