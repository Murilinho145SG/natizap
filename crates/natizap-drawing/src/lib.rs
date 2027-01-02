//! Lines and words drawn into the pixels of a picture the user makes: a
//! photo before it is sent, a sticker. Smooth-edged, through the SVG
//! renderer GPUI already carries.
//!
//! Words are written in natizap's own typeface and emoji, and in the
//! system's fonts where those have no letters, such as Arabic's. Reading
//! the system's fonts takes a moment the first time: draw off the UI
//! thread.

use std::fmt::Write as _;
use std::sync::{Arc, LazyLock};

use image::RgbaImage;
use natizap_ui::theme::{EMOJI_FONT, UI_FONT};
use natizap_ui::{PICTURE_FONTS, is_right_to_left};
use resvg::tiny_skia::{self, LineCap, LineJoin, Paint, Pixmap, Stroke, Transform};
use resvg::usvg::{self, fontdb};

/// The colors lines and words are drawn in. They are the picture's
/// content, not the interface's, so they stay the same whatever theme is
/// in use.
pub const INKS: [u32; 7] = [
    0x00ff_ffff,
    0x0016_1616,
    0x00e5_3935,
    0x00fd_d835,
    0x0043_a047,
    0x001e_88e5,
    0x008e_24aa,
];

/// The space between lines of words, for each pixel of their size.
const LEADING: f32 = 1.2;
/// How far words kept whole on a picture stay from its edges, for each
/// pixel of its shorter side.
const MARGIN: f32 = 0.02;
/// How thick an outline is, for each pixel of the words' size.
const OUTLINE: f32 = 0.16;

/// The typefaces words are written in: natizap's first, so they are the
/// ones used wherever they have the letter.
static FONTS: LazyLock<Arc<fontdb::Database>> = LazyLock::new(|| {
    let mut database = fontdb::Database::new();
    for bytes in PICTURE_FONTS {
        database.load_font_source(fontdb::Source::Binary(Arc::new(bytes)));
    }
    database.load_system_fonts();
    Arc::new(database)
});

/// Where words stand around the point they are written at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// They start at it, centered on it from top to bottom.
    Start,
    /// They are centered on it both ways.
    Middle,
}

/// Words to write, on as many lines as they have.
#[derive(Debug, Clone, Copy)]
pub struct Lettering<'a> {
    /// What to write.
    pub text: &'a str,
    /// The letters' color, 0xRRGGBB.
    pub color: u32,
    /// The color around the letters, if they are outlined.
    pub outline: Option<u32>,
    /// How tall letters are, in pixels.
    pub size: f32,
    /// Where the words stand.
    pub anchor: Anchor,
    /// Whether they are kept whole on the picture: written smaller when
    /// too long for it, and moved when they would be past its edges.
    pub whole: bool,
}

/// The part of a picture words cover, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Covered {
    /// The point they were written at, which moves when they are kept
    /// whole on the picture.
    pub at: (f32, f32),
    /// The left edge.
    pub left: f32,
    /// The top edge.
    pub top: f32,
    /// The right edge.
    pub right: f32,
    /// The bottom edge.
    pub bottom: f32,
}

/// Draws a line through `points` (in pixels), `width` pixels wide, round
/// at its ends and bends.
pub fn stroke(image: &mut RgbaImage, points: &[(f32, f32)], color: u32, width: f32) {
    let Some(&(first_x, first_y)) = points.first() else {
        return;
    };
    let reach = width / 2.0 + 1.0;
    let (mut left, mut top, mut right, mut bottom) = (first_x, first_y, first_x, first_y);
    for &(x, y) in points {
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    let Some(patch) = Patch::around(
        image,
        left - reach,
        top - reach,
        right + reach,
        bottom + reach,
    ) else {
        return;
    };
    let mut line = tiny_skia::PathBuilder::new();
    line.move_to(first_x, first_y);
    if points.len() == 1 {
        // A click leaves a dot: a line too short to see, with round ends.
        line.line_to(first_x + 0.01, first_y);
    }
    for &(x, y) in &points[1..] {
        line.line_to(x, y);
    }
    let Some(line) = line.finish() else {
        return;
    };
    let mut pixmap = patch.pixmap;
    pixmap.stroke_path(
        &line,
        &paint(color),
        &Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        },
        patch.offset,
        None,
    );
    blend(image, &pixmap, patch.left, patch.top);
}

/// Writes `words` at the point `at` (in pixels), returning what they cover;
/// `None` when there is nothing to see.
pub fn write(image: &mut RgbaImage, at: (f32, f32), words: &Lettering<'_>) -> Option<Covered> {
    if words.text.trim().is_empty() {
        return None;
    }
    let mut at = at;
    let mut tree = lay_out(image.dimensions(), at, words)?;
    if words.whole {
        let (width, height) = (float(image.width()), float(image.height()));
        let margin = width.min(height) * MARGIN;
        let bounds = tree.root().abs_layer_bounding_box();
        let (most_width, most_height) = (width - 2.0 * margin, height - 2.0 * margin);
        let smaller = (most_width / bounds.width())
            .min(most_height / bounds.height())
            .min(1.0);
        let fitted = Lettering {
            size: words.size * smaller,
            ..*words
        };
        tree = lay_out(image.dimensions(), at, &fitted)?;
        let bounds = tree.root().abs_layer_bounding_box();
        let moved = (
            inward(bounds.left(), bounds.right(), margin, width - margin),
            inward(bounds.top(), bounds.bottom(), margin, height - margin),
        );
        if moved != (0.0, 0.0) {
            at = (at.0 + moved.0, at.1 + moved.1);
            tree = lay_out(image.dimensions(), at, &fitted)?;
        }
    }
    let bounds = tree.root().abs_layer_bounding_box();
    let patch = Patch::around(
        image,
        bounds.left() - 1.0,
        bounds.top() - 1.0,
        bounds.right() + 1.0,
        bounds.bottom() + 1.0,
    )?;
    let mut pixmap = patch.pixmap;
    resvg::render(&tree, patch.offset, &mut pixmap.as_mut());
    blend(image, &pixmap, patch.left, patch.top);
    Some(Covered {
        at,
        left: bounds.left(),
        top: bounds.top(),
        right: bounds.right(),
        bottom: bounds.bottom(),
    })
}

/// How far what spans `from` to `to` moves to be between `least` and
/// `most`.
fn inward(from: f32, to: f32, least: f32, most: f32) -> f32 {
    (least - from).max(0.0) + (most - to).min(0.0)
}

/// Lays `words` out at `at` on a picture of `width` by `height` pixels.
fn lay_out(
    (width, height): (u32, u32),
    at: (f32, f32),
    words: &Lettering<'_>,
) -> Option<usvg::Tree> {
    let Lettering { color, size, .. } = *words;
    let anchor = match words.anchor {
        Anchor::Start => "start",
        Anchor::Middle => "middle",
    };
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\">\
         <g font-family=\"{UI_FONT}, {EMOJI_FONT}\" font-weight=\"700\" \
         font-size=\"{size}\" fill=\"#{color:06x}\" text-anchor=\"{anchor}\""
    );
    if let Some(outline) = words.outline {
        let _ = write!(
            svg,
            " stroke=\"#{outline:06x}\" stroke-width=\"{}\" stroke-linejoin=\"round\" \
             paint-order=\"stroke\"",
            size * OUTLINE
        );
    }
    svg.push('>');
    let lines: Vec<&str> = words.text.lines().collect();
    let (x, middle) = (at.0, float_of(lines.len().saturating_sub(1)) / 2.0);
    for (index, line) in lines.into_iter().enumerate() {
        let y = at.1 + (float_of(index) - middle) * size * LEADING;
        let _ = write!(
            svg,
            "<text x=\"{x}\" y=\"{y}\" dominant-baseline=\"central\" xml:space=\"preserve\">"
        );
        // The renderer lays every line out left to right; the isolate
        // turns one written the other way around, punctuation and all.
        let turned = is_right_to_left(line);
        if turned {
            svg.push('\u{2067}');
        }
        escape(line, &mut svg);
        if turned {
            svg.push('\u{2069}');
        }
        svg.push_str("</text>");
    }
    svg.push_str("</g></svg>");
    let options = usvg::Options {
        fontdb: Arc::clone(&FONTS),
        font_family: UI_FONT.to_owned(),
        ..usvg::Options::default()
    };
    usvg::Tree::from_str(&svg, &options)
        .inspect_err(|error| tracing::warn!(%error, "could not lay out words on a picture"))
        .ok()
}

fn escape(text: &str, svg: &mut String) {
    for character in text.chars() {
        match character {
            '&' => svg.push_str("&amp;"),
            '<' => svg.push_str("&lt;"),
            '>' => svg.push_str("&gt;"),
            other => svg.push(other),
        }
    }
}

/// The part of a picture something is drawn on: a transparent pixmap no
/// bigger than what it covers, so a stroke on a large photo does not take
/// a second photo's worth of memory.
struct Patch {
    pixmap: Pixmap,
    left: u32,
    top: u32,
    /// Moves drawing from the picture's pixels onto the patch's.
    offset: Transform,
}

impl Patch {
    fn around(image: &RgbaImage, left: f32, top: f32, right: f32, bottom: f32) -> Option<Self> {
        let (width, height) = image.dimensions();
        let clamp = |value: f32, most: u32| value.max(0.0).min(float(most));
        let (left, top) = (clamp(left, width).floor(), clamp(top, height).floor());
        let (right, bottom) = (clamp(right, width).ceil(), clamp(bottom, height).ceil());
        let pixmap = Pixmap::new(whole(right - left), whole(bottom - top))?;
        Some(Self {
            pixmap,
            left: whole(left),
            top: whole(top),
            offset: Transform::from_translate(-left, -top),
        })
    }
}

fn paint(color: u32) -> Paint<'static> {
    let [_, red, green, blue] = color.to_be_bytes();
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, green, blue, 255);
    paint.anti_alias = true;
    paint
}

/// Lays `pixmap` over the picture with its top left corner at `left`,
/// `top`.
fn blend(image: &mut RgbaImage, pixmap: &Pixmap, left: u32, top: u32) {
    let width = pixmap.width();
    for ((x, y), source) in (0..pixmap.height())
        .flat_map(|y| (0..width).map(move |x| (left + x, top + y)))
        .zip(pixmap.pixels())
    {
        let alpha = source.alpha();
        if alpha == 0 {
            continue;
        }
        let Some(pixel) = image.get_pixel_mut_checked(x, y) else {
            continue;
        };
        // The pixmap's colors are already multiplied by their alpha, the
        // picture's are not.
        let under_alpha = u32::from(pixel[3]) * u32::from(255 - alpha) / 255;
        let whole_alpha = u32::from(alpha) + under_alpha;
        let over = |premultiplied: u8, under: u8| {
            let mixed = (u32::from(premultiplied) * 255 + u32::from(under) * under_alpha)
                .checked_div(whole_alpha)
                .unwrap_or_default();
            u8::try_from(mixed).unwrap_or(u8::MAX)
        };
        let [red, green, blue, _] = pixel.0;
        pixel.0 = [
            over(source.red(), red),
            over(source.green(), green),
            over(source.blue(), blue),
            u8::try_from(whole_alpha).unwrap_or(u8::MAX),
        ];
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a picture has few lines of words"
)]
fn float_of(count: usize) -> f32 {
    count as f32
}

/// A length in pixels as a number to compute with.
#[expect(
    clippy::cast_precision_loss,
    reason = "a picture's sides are far below f32's exact range"
)]
fn float(length: u32) -> f32 {
    length as f32
}

/// `length` in whole pixels.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "lengths are kept inside the picture"
)]
fn whole(length: f32) -> u32 {
    length.max(0.0) as u32
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    const WORDS: Lettering<'_> = Lettering {
        text: "HELLO",
        color: 0x00ff_0000,
        outline: None,
        size: 60.0,
        anchor: Anchor::Middle,
        whole: false,
    };

    fn clear() -> RgbaImage {
        RgbaImage::new(400, 400)
    }

    #[test]
    fn words_on_a_clear_picture_keep_their_color_to_the_edge() {
        let mut picture = clear();
        assert!(write(&mut picture, (200.0, 200.0), &WORDS).is_some());
        let mut edges = 0;
        for Rgba([red, green, blue, alpha]) in picture.pixels().copied() {
            if (1..255).contains(&alpha) {
                edges += 1;
            }
            if alpha > 8 {
                assert!(red > 240, "{red} at alpha {alpha}");
                assert_eq!((green, blue), (0, 0));
            }
        }
        assert!(edges > 0, "no smooth edges");
    }

    #[test]
    fn words_are_centered_line_under_line() {
        let covered = |text| {
            let words = Lettering { text, ..WORDS };
            write(&mut clear(), (200.0, 200.0), &words)
        };
        let (Some(one), Some(three)) = (covered("HELLO"), covered("HELLO\nHELLO\nHELLO")) else {
            panic!("nothing written");
        };
        for lines in [one, three] {
            assert!((f32::midpoint(lines.left, lines.right) - 200.0).abs() < 4.0);
            assert!((f32::midpoint(lines.top, lines.bottom) - 200.0).abs() < 16.0);
        }
        assert!(three.bottom - three.top > 2.0 * (one.bottom - one.top));
    }

    #[test]
    fn words_kept_whole_shrink_and_move_onto_the_picture() {
        for (text, at) in [
            ("A very long thing to write on a sticker", (200.0, 200.0)),
            ("HELLO\nHELLO", (390.0, 395.0)),
            ("1\n2\n3\n4\n5\n6\n7\n8\n9\n10", (0.0, 0.0)),
        ] {
            let words = Lettering {
                text,
                whole: true,
                ..WORDS
            };
            let Some(covered) = write(&mut clear(), at, &words) else {
                panic!("nothing written");
            };
            assert!(covered.left >= 0.0 && covered.right <= 400.0, "{covered:?}");
            assert!(covered.top >= 0.0 && covered.bottom <= 400.0, "{covered:?}");
        }
    }

    #[test]
    fn an_outline_surrounds_the_letters_without_covering_them() {
        let words = Lettering {
            outline: Some(0x00ff_ffff),
            ..WORDS
        };
        let mut picture = clear();
        write(&mut picture, (200.0, 200.0), &words);
        let count = |wanted: [u8; 4]| picture.pixels().filter(|pixel| pixel.0 == wanted).count();
        let mut plain = clear();
        write(&mut plain, (200.0, 200.0), &WORDS);
        let red = [255, 0, 0, 255];
        assert_eq!(
            count(red),
            plain.pixels().filter(|pixel| pixel.0 == red).count()
        );
        assert!(count([255, 255, 255, 255]) > 500);
    }

    #[test]
    fn nothing_to_write_covers_nothing() {
        let words = Lettering { text: " ", ..WORDS };
        assert_eq!(write(&mut clear(), (200.0, 200.0), &words), None);
    }
}
