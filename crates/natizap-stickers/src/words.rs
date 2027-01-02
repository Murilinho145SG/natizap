//! Words written on a sticker, over its picture and the clear part around
//! it.

use image::RgbaImage;
use natizap_drawing::{Anchor, Covered, INKS, Lettering, write};

use crate::making::SIDE;

/// How tall letters are at first, as a fraction of the sticker's side.
const FIRST_SIZE: f32 = 0.15;
/// The smallest and the tallest they may be.
pub(crate) const LEAST_SIZE: f32 = 0.06;
pub(crate) const MOST_SIZE: f32 = 0.4;
/// How light an ink is before it takes a dark outline, from 0 to 255.
const LIGHT: u32 = 160;

/// Words on a sticker, on as many lines as they have.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Words {
    pub(crate) text: String,
    /// Their middle, as fractions of the sticker's sides.
    pub(crate) at: (f32, f32),
    /// How tall their letters are, as a fraction of the sticker's side.
    pub(crate) size: f32,
    /// Their color's place in [`INKS`].
    pub(crate) ink: usize,
    /// Whether a line around the letters tells them from the picture.
    pub(crate) outlined: bool,
}

impl Words {
    /// Words yet to be written, clear of `others`: under the picture's
    /// middle, then over it, then on it.
    pub(crate) fn new(others: &[Self]) -> Self {
        let free = |y: f32| {
            others
                .iter()
                .all(|other| (other.at.1 - y).abs() > FIRST_SIZE)
        };
        let y = [0.85, 0.15, 0.5].into_iter().find(|y| free(*y));
        Self {
            text: String::new(),
            at: (0.5, y.unwrap_or(0.5)),
            size: FIRST_SIZE,
            ink: 0,
            outlined: true,
        }
    }

    /// Moves them by `by`, in fractions of the sticker's sides, their
    /// middle kept on it.
    pub(crate) fn drag(&mut self, by: (f32, f32)) {
        self.at = (
            (self.at.0 + by.0).clamp(0.0, 1.0),
            (self.at.1 + by.1).clamp(0.0, 1.0),
        );
    }

    /// Writes them on `sticker`, returning what they cover of it, as
    /// fractions of its sides; `None` when they say nothing.
    pub(crate) fn letter(&self, sticker: &mut RgbaImage) -> Option<Covered> {
        let side = side();
        let color = INKS.get(self.ink).copied().unwrap_or_default();
        let covered = write(
            sticker,
            (self.at.0 * side, self.at.1 * side),
            &Lettering {
                text: self.text.trim(),
                color,
                outline: self.outlined.then(|| around(color)),
                size: self.size * side,
                anchor: Anchor::Middle,
                whole: true,
            },
        )?;
        Some(Covered {
            at: (covered.at.0 / side, covered.at.1 / side),
            left: covered.left / side,
            top: covered.top / side,
            right: covered.right / side,
            bottom: covered.bottom / side,
        })
    }
}

#[expect(clippy::cast_precision_loss, reason = "a sticker is 512 pixels wide")]
fn side() -> f32 {
    SIDE as f32
}

/// The outline telling letters of `color` from any picture: dark around
/// light ones, white around the rest.
fn around(color: u32) -> u32 {
    let [_, red, green, blue] = color.to_be_bytes().map(u32::from);
    let light = (red * 299 + green * 587 + blue * 114) / 1000;
    if light > LIGHT { INKS[1] } else { INKS[0] }
}

/// The words a press at `at`, in fractions of the sticker's sides, falls
/// on, given what each covers: the last written when several do.
pub(crate) fn under(covered: &[Option<Covered>], at: (f32, f32)) -> Option<usize> {
    covered.iter().rposition(|covered| {
        covered.is_some_and(|covered| {
            (covered.left..covered.right).contains(&at.0)
                && (covered.top..covered.bottom).contains(&at.1)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Words {
        Words {
            text: text.to_owned(),
            ..Words::new(&[])
        }
    }

    #[test]
    fn a_press_finds_the_words_under_it_wherever_they_were_dragged() {
        let mut sticker = RgbaImage::new(SIDE, SIDE);
        let mut moved = words("HELLO");
        moved.drag((0.0, -0.7));
        let covered = [
            words("").letter(&mut sticker),
            words("WORLD").letter(&mut sticker),
            moved.letter(&mut sticker),
        ];
        assert_eq!(under(&covered, (0.5, 0.85)), Some(1));
        assert_eq!(under(&covered, (0.5, 0.15)), Some(2));
        assert_eq!(under(&covered, (0.5, 0.5)), None);
    }

    #[test]
    fn words_cannot_be_dragged_off_the_sticker() {
        let mut words = words("HELLO");
        words.drag((-3.0, 3.0));
        assert_eq!(words.at, (0.0, 1.0));
    }

    #[test]
    fn new_words_do_not_cover_those_written_before() {
        let first = words("one");
        let second = Words::new(std::slice::from_ref(&first));
        assert!((first.at.1 - second.at.1).abs() > FIRST_SIZE);
    }
}
