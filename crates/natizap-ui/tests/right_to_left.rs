//! Text written right to left wraps in reading order, one row at a time,
//! and is found where it is drawn (`patches/gpui`).
//!
//! It drives cosmic-text on Linux and DirectWrite on Windows, the shapers
//! GPUI draws with on each, with only the bundled Figtree loaded: it has
//! no Arabic letters, so each shows as the same empty box, but the
//! bidirectional algorithm orders them as it orders real ones, and the
//! test does not hang on the system's fonts. A Windows-only case at the
//! end shapes real Arabic in Segoe UI and checks the glyphs themselves
//! run right to left.
#![cfg(any(target_os = "linux", target_os = "windows"))]

use std::borrow::Cow;
use std::sync::Arc;

use gpui::{
    Font, FontWeight, Pixels, PlatformTextSystem, TextAlign, TextRun, TextSystem, WindowTextSystem,
    WrappedLine, font, point, px,
};
#[cfg(target_os = "linux")]
use gpui_wgpu::CosmicTextSystem;
#[cfg(target_os = "windows")]
use gpui_windows::DirectWriteTextSystem;

const FIGTREE: &[u8] = include_bytes!("../assets/fonts/figtree/Figtree-Regular.ttf");
const FIGTREE_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/figtree/Figtree-SemiBold.ttf");
const FONT_SIZE: Pixels = px(15.);
const LINE_HEIGHT: Pixels = px(20.);
const WIDTH: Pixels = px(150.);
/// "I am fine, thanks! I will send you the file tomorrow at 10 in the
/// morning, do not worry about that".
const ARABIC: &str = "أنا بخير شكرا سأرسل لك الملف غدا في الساعة 10 صباحا لا تقلق بشأن ذلك أبدا";

/// Shapes `text` in Figtree, each run `(bytes, weight)`, wrapped at
/// `wrap_width`.
#[expect(
    clippy::expect_used,
    reason = "the bundled font always loads and shapes"
)]
fn shaped_in_runs(
    text: &str,
    runs: &[(usize, FontWeight)],
    wrap_width: Option<Pixels>,
) -> WrappedLine {
    #[cfg(target_os = "linux")]
    let platform_system: Arc<dyn PlatformTextSystem> =
        Arc::new(CosmicTextSystem::new_without_system_fonts("Figtree"));
    #[cfg(target_os = "windows")]
    let platform_system: Arc<dyn PlatformTextSystem> =
        Arc::new(DirectWriteTextSystem::new().expect("DirectWrite loads"));
    let system = Arc::new(TextSystem::new(platform_system));
    system
        .add_fonts(vec![
            Cow::Borrowed(FIGTREE),
            Cow::Borrowed(FIGTREE_SEMIBOLD),
        ])
        .expect("Figtree loads");
    let runs = runs
        .iter()
        .map(|&(len, weight)| TextRun {
            len,
            font: Font {
                weight,
                ..font("Figtree")
            },
            ..TextRun::default()
        })
        .collect::<Vec<_>>();
    WindowTextSystem::new(system)
        .shape_text(text.to_owned().into(), FONT_SIZE, &runs, wrap_width, None)
        .expect("the text shapes")
        .into_iter()
        .next()
        .expect("one paragraph")
}

fn shaped(text: &str, wrap_width: Option<Pixels>) -> WrappedLine {
    shaped_in_runs(text, &[(text.len(), FontWeight::NORMAL)], wrap_width)
}

/// How wide row `row` of `line` is.
fn row_width(line: &WrappedLine, row: usize) -> Pixels {
    WIDTH - line.row_offset(row, TextAlign::Right, WIDTH)
}

/// The byte drawn at the right end of row `row`, if one is.
#[expect(clippy::cast_precision_loss, reason = "a handful of rows")]
fn rightmost(line: &WrappedLine, row: usize) -> Result<usize, usize> {
    let y = LINE_HEIGHT * (row as f32 + 0.5);
    line.index_for_position(point(row_width(line, row) - px(1.), y), LINE_HEIGHT)
}

#[test]
fn rows_fit_and_read_from_the_right_in_order() {
    let line = shaped(ARABIC, Some(WIDTH));
    let rows = line.wrap_boundaries().len() + 1;
    assert!(rows >= 3, "{rows} rows");
    for row in 0..rows {
        assert!(row_width(&line, row) <= WIDTH, "row {row} overflows");
    }
    // Each row starts at its right end, where the one before left off.
    assert_eq!(rightmost(&line, 0), Ok(0));
    let starts = (0..rows)
        .map(|row| rightmost(&line, row).unwrap_or_else(|end| panic!("row {row} is empty: {end}")))
        .collect::<Vec<_>>();
    assert!(starts.is_sorted(), "{starts:?}");
    for start in &starts[1..] {
        assert_eq!(&ARABIC[start - 1..*start], " ", "a row starts mid-word");
    }
}

#[test]
fn caret_positions_land_back_on_their_byte() {
    let line = shaped(ARABIC, Some(WIDTH));
    // Digits run left to right, their carets on their left edge.
    for (index, _) in ARABIC.char_indices().filter(|(_, c)| c.is_alphabetic()) {
        let Some(position) = line.position_for_index(index, LINE_HEIGHT) else {
            panic!("byte {index} has no place");
        };
        // The caret sits on a letter's right edge, the side it starts on.
        let inside = point(position.x - px(1.), position.y + LINE_HEIGHT / 2.);
        assert_eq!(line.index_for_position(inside, LINE_HEIGHT), Ok(index));
    }
}

#[test]
fn left_to_right_paragraphs_keep_reading_from_the_left() {
    let text = "Meeting مع أحمد tomorrow";
    let line = shaped(text, Some(WIDTH));
    let first = line.index_for_position(point(px(1.), LINE_HEIGHT / 2.), LINE_HEIGHT);
    assert_eq!(first, Ok(0));
    let end = line.position_for_index(text.len(), LINE_HEIGHT);
    assert!(end.is_some_and(|end| end.x > px(0.)), "{end:?}");
}

#[test]
fn a_change_of_font_keeps_the_reading_order() {
    let bold = "مهم جدا";
    let text = "مهم جدا: لا تنس إحضار الوثائق";
    let runs = [
        (bold.len(), FontWeight::SEMIBOLD),
        (text.len() - bold.len(), FontWeight::NORMAL),
    ];
    let line = shaped_in_runs(text, &runs, Some(WIDTH * 3.));
    assert_eq!(rightmost(&line, 0), Ok(0));
}

/// On Windows the glyphs themselves must run right to left: drawn left to
/// right, their bytes descend, which is how DirectWrite hands an Arabic
/// run over. cosmic-text already does this on Linux.
#[cfg(target_os = "windows")]
#[test]
fn directwrite_draws_arabic_from_the_right() -> anyhow::Result<()> {
    use gpui::FontRun;

    let platform = DirectWriteTextSystem::new()?;
    let font_id = platform.font_id(&Font {
        family: "Segoe UI".into(),
        ..Default::default()
    })?;
    // "marhaba": five Arabic letters, two UTF-8 bytes each.
    let text = "\u{0645}\u{0631}\u{062D}\u{0628}\u{0627}";
    let layout = platform.layout_line(
        text,
        FONT_SIZE,
        &[FontRun {
            len: text.len(),
            font_id,
        }],
    );
    let glyphs: Vec<_> = layout.runs.iter().flat_map(|run| &run.glyphs).collect();
    let indices: Vec<usize> = glyphs.iter().map(|glyph| glyph.index).collect();
    let mut deduped = indices.clone();
    deduped.dedup();
    assert_eq!(
        deduped,
        [8, 6, 4, 2, 0],
        "glyph bytes left to right: {indices:?}"
    );
    let positions: Vec<_> = glyphs.iter().map(|glyph| glyph.position.x).collect();
    assert!(positions.is_sorted(), "glyph x positions: {positions:?}");

    // Splitting inside the run partitions by byte without panicking.
    let split = "\u{0645}\u{0631}".len();
    let (left, right) = layout.split_at(split);
    assert!(
        left.runs
            .iter()
            .flat_map(|run| &run.glyphs)
            .all(|glyph| glyph.index < split),
        "left of the split holds a later byte"
    );
    assert!(
        right
            .runs
            .iter()
            .flat_map(|run| &run.glyphs)
            .all(|glyph| glyph.index < right.len),
        "right of the split was not rebased"
    );
    Ok(())
}
