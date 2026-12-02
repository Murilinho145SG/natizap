//! Lines and words drawn into a photo's pixels, smooth-edged, through the
//! SVG renderer GPUI already carries.

use std::fmt::Write as _;
use std::sync::Arc;

use image::RgbaImage;
use natizap_ui::PICTURE_FONTS;
use natizap_ui::theme::{EMOJI_FONT, UI_FONT};
use resvg::tiny_skia::{self, LineCap, LineJoin, Paint, Pixmap, Stroke, Transform};
use resvg::usvg::{self, fontdb};

use super::edit::{float, whole};

/// The typefaces words are written into photos in.
#[derive(Debug, Clone)]
pub(crate) struct Fonts(Arc<fontdb::Database>);

impl Fonts {
    pub(crate) fn new() -> Self {
        let mut database = fontdb::Database::new();
        for bytes in PICTURE_FONTS {
            database.load_font_source(fontdb::Source::Binary(Arc::new(bytes)));
        }
        Self(Arc::new(database))
    }
}

/// Draws a line through `points` (in pixels), `width` pixels wide, round
/// at its ends and bends.
pub(crate) fn stroke(image: &mut RgbaImage, points: &[(f32, f32)], color: u32, width: f32) {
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

/// Writes `text` starting at `start` (in pixels), centered on it from
/// top to bottom, `size` pixels tall.
pub(crate) fn text(
    image: &mut RgbaImage,
    start: (f32, f32),
    text: &str,
    color: u32,
    size: f32,
    fonts: &Fonts,
) {
    let (width, height) = image.dimensions();
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\">\
         <text x=\"{}\" y=\"{}\" font-family=\"{UI_FONT}, {EMOJI_FONT}\" font-weight=\"700\" \
         font-size=\"{size}\" fill=\"#{color:06x}\" text-anchor=\"start\" \
         dominant-baseline=\"central\" xml:space=\"preserve\">",
        start.0, start.1
    );
    for character in text.chars() {
        match character {
            '&' => svg.push_str("&amp;"),
            '<' => svg.push_str("&lt;"),
            '>' => svg.push_str("&gt;"),
            other => {
                let _ = svg.write_char(other);
            }
        }
    }
    svg.push_str("</text></svg>");
    let options = usvg::Options {
        fontdb: Arc::clone(&fonts.0),
        font_family: UI_FONT.to_owned(),
        ..usvg::Options::default()
    };
    let tree = match usvg::Tree::from_str(&svg, &options) {
        Ok(tree) => tree,
        Err(error) => {
            tracing::warn!(%error, "could not lay out words written on a photo");
            return;
        }
    };
    let bounds = tree.root().abs_layer_bounding_box();
    let Some(patch) = Patch::around(
        image,
        bounds.left() - 1.0,
        bounds.top() - 1.0,
        bounds.right() + 1.0,
        bounds.bottom() + 1.0,
    ) else {
        return;
    };
    let mut pixmap = patch.pixmap;
    resvg::render(&tree, patch.offset, &mut pixmap.as_mut());
    blend(image, &pixmap, patch.left, patch.top);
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
        // The pixmap's colors are already multiplied by their alpha.
        let over = |premultiplied: u8, under: u8| {
            let mixed = u32::from(premultiplied) + u32::from(under) * u32::from(255 - alpha) / 255;
            u8::try_from(mixed).unwrap_or(u8::MAX)
        };
        let [red, green, blue, under_alpha] = pixel.0;
        pixel.0 = [
            over(source.red(), red),
            over(source.green(), green),
            over(source.blue(), blue),
            over(alpha, under_alpha),
        ];
    }
}
