//! natizap: wrapping lines that hold right-to-left text.
//!
//! GPUI shapes a line once, in visual order, and wraps it by walking its
//! glyphs from left to right. That is logical order only for left-to-right
//! text: a right-to-left paragraph came out with its rows in reverse, cut in
//! the middle of words, and painted past its bounds. Here such a line is
//! broken in logical order instead, and every row is shaped on its own, so
//! the bidirectional algorithm orders each row the way UAX #9 asks (its
//! rules L1 and L2 apply line by line), in the paragraph's direction. The
//! rows are then laid side by side in one [`LineLayout`], with a wrap
//! boundary at each row's first glyph: the shape the rest of GPUI already
//! paints.

use super::{FontRun, LineLayout, LineWrapper, ShapedGlyph, ShapedRun, WrapBoundary};
use crate::{Pixels, PlatformTextSystem, Point, point, px};
use smallvec::{SmallVec, smallvec};
use std::ops::Range;

/// The rows of a line holding right-to-left text, in logical order.
#[derive(Clone, Debug, Default)]
pub(crate) struct BidiRows {
    rows: SmallVec<[BidiRow; 1]>,
    /// Whether the paragraph runs right to left.
    rtl: bool,
}

#[derive(Clone, Debug)]
struct BidiRow {
    /// The bytes of the line this row shows, trailing blanks included.
    range: Range<usize>,
    /// Where the row's shaped text ends: its trailing blanks have no glyphs.
    text_end: usize,
}

/// Whether `text` runs right to left, judged by its first letter with a
/// strong direction, or `None` when it holds no right-to-left letter and
/// GPUI's own wrapping is right.
pub(crate) fn paragraph_direction(text: &str) -> Option<bool> {
    if !text.chars().any(is_rtl) {
        return None;
    }
    Some(
        text.chars()
            .find(|c| is_rtl(*c) || c.is_alphabetic())
            .is_some_and(is_rtl),
    )
}

/// Letters of the scripts written right to left: Hebrew, Arabic, Syriac,
/// Thaana, N'Ko, Samaritan, Mandaic, their presentation forms, and the
/// historic ones above the basic plane. Their digits run left to right.
fn is_rtl(c: char) -> bool {
    matches!(c,
        '\u{0590}'..='\u{08FF}'
        | '\u{FB1D}'..='\u{FDFF}'
        | '\u{FE70}'..='\u{FEFF}'
        | '\u{10800}'..='\u{10FFF}'
        | '\u{1E800}'..='\u{1EFFF}'
    ) && !c.is_numeric()
}

/// Breaks `text`, shaped unwrapped as `unwrapped`, into rows no wider than
/// `wrap_width` (at most `max_lines` of them), in logical order. Rows break
/// where Unicode allows a line to, or inside a word too long for a row of its
/// own; blanks at a row's end hang past it.
fn logical_rows(
    text: &str,
    unwrapped: &LineLayout,
    wrap_width: Option<Pixels>,
    max_lines: Option<usize>,
) -> SmallVec<[Range<usize>; 1]> {
    let Some(wrap_width) = wrap_width else {
        return smallvec![0..text.len()];
    };
    let mut clusters = cluster_advances(unwrapped);
    clusters.sort_by_key(|(index, _)| *index);
    clusters.dedup_by(|(index, advance), (kept, total)| {
        let same = index == kept;
        if same {
            *total += *advance;
        }
        same
    });
    let breaks = LineWrapper::break_indices(text).collect::<Vec<_>>();
    let mut rows = SmallVec::new();
    let mut row_start = 0;
    let mut row_width = px(0.);
    let mut candidate: Option<(usize, Pixels)> = None;
    for (index, advance) in clusters {
        if index > row_start && breaks.binary_search(&index).is_ok() {
            candidate = Some((index, row_width));
        }
        let blank = text[index..]
            .chars()
            .next()
            .is_some_and(char::is_whitespace);
        let may_add_row = max_lines.is_none_or(|max| rows.len() + 1 < max);
        if !blank && index > row_start && row_width + advance > wrap_width && may_add_row {
            let (at, before) = candidate.take().unwrap_or((index, row_width));
            rows.push(row_start..at);
            row_start = at;
            row_width -= before;
        }
        row_width += advance;
    }
    rows.push(row_start..text.len());
    rows
}

/// Each glyph's byte index and advance.
fn cluster_advances(layout: &LineLayout) -> Vec<(usize, Pixels)> {
    let glyphs = left_to_right(layout);
    glyphs
        .iter()
        .enumerate()
        .map(|(ix, glyph)| {
            let next_x = glyphs
                .get(ix + 1)
                .map_or(layout.width, |next| next.position.x);
            (glyph.index, (next_x - glyph.position.x).max(px(0.)))
        })
        .collect()
}

/// `text`, which holds right-to-left letters, wrapped as described in the
/// module comment: the rows side by side, the wrap boundaries between them
/// and the rows themselves, for hit testing.
pub(crate) fn wrap(
    text: &str,
    rtl: bool,
    font_size: Pixels,
    runs: &[FontRun],
    wrap_width: Option<Pixels>,
    max_lines: Option<usize>,
    unwrapped: &LineLayout,
    platform: &dyn PlatformTextSystem,
) -> (LineLayout, SmallVec<[WrapBoundary; 1]>, BidiRows) {
    // A mark of the paragraph's direction before each row keeps a row that
    // starts with a word of the other direction from turning around.
    let mark = if rtl { '\u{200F}' } else { '\u{200E}' };
    let mark_len = mark.len_utf8();
    let mut layout = LineLayout {
        font_size,
        width: px(0.),
        ascent: unwrapped.ascent,
        descent: unwrapped.descent,
        runs: Vec::new(),
        len: text.len(),
    };
    let mut boundaries = SmallVec::new();
    let mut rows: SmallVec<[BidiRow; 1]> = SmallVec::new();
    for range in logical_rows(text, unwrapped, wrap_width, max_lines) {
        let text_end = range.start + text[range.clone()].trim_end().len();
        let mut row_runs = clip_runs(runs, range.start..text_end);
        let shaped = match row_runs.first_mut() {
            Some(first) => {
                first.len += mark_len;
                let mut shaped = String::with_capacity(mark_len + text_end - range.start);
                shaped.push(mark);
                shaped.push_str(&text[range.start..text_end]);
                platform.layout_line(&shaped, font_size, &row_runs)
            }
            None => LineLayout::default(),
        };
        // Painting takes a row's first glyph for its left edge.
        let mut glyphs = row_glyphs(&shaped, mark_len, range.start);
        glyphs
            .sort_by(|(_, a), (_, b)| f32::from(a.position.x).total_cmp(&f32::from(b.position.x)));
        if glyphs.is_empty() {
            // Only blanks, which belong to the row before.
            match rows.last_mut() {
                Some(previous) => previous.range.end = range.end,
                None => rows.push(BidiRow { range, text_end }),
            }
            continue;
        }
        layout.ascent = layout.ascent.max(shaped.ascent);
        layout.descent = layout.descent.max(shaped.descent);
        let left = glyphs
            .iter()
            .map(|(_, glyph)| glyph.position.x)
            .fold(Pixels::MAX, Pixels::min);
        let right = shaped.width - removed_width(&shaped, mark_len);
        let row_first_run = layout.runs.len();
        if !rows.is_empty() {
            boundaries.push(WrapBoundary {
                run_ix: row_first_run,
                glyph_ix: 0,
            });
        }
        for (font_id, mut glyph) in glyphs {
            glyph.position.x = glyph.position.x - left + layout.width;
            let in_row = layout.runs.len() > row_first_run;
            match layout.runs.last_mut() {
                Some(run) if in_row && run.font_id == font_id => run.glyphs.push(glyph),
                _ => layout.runs.push(ShapedRun {
                    font_id,
                    glyphs: vec![glyph],
                }),
            }
        }
        layout.width += (right - left).max(px(0.));
        rows.push(BidiRow { range, text_end });
    }
    (layout, boundaries, BidiRows { rows, rtl })
}

/// The runs of `runs` that fall in `range`, cut to it.
fn clip_runs(runs: &[FontRun], range: Range<usize>) -> SmallVec<[FontRun; 2]> {
    let mut clipped = SmallVec::new();
    let mut start = 0;
    for run in runs {
        let end = start + run.len;
        let (from, to) = (start.max(range.start), end.min(range.end));
        if from < to {
            clipped.push(FontRun {
                len: to - from,
                font_id: run.font_id,
            });
        }
        start = end;
    }
    clipped
}

/// The glyphs of a row shaped behind a direction mark, without the mark's,
/// moved to close the gap it left and indexed into the whole line.
fn row_glyphs(
    shaped: &LineLayout,
    mark_len: usize,
    row_start: usize,
) -> Vec<(crate::FontId, ShapedGlyph)> {
    let removed = removed_glyphs(shaped, mark_len);
    shaped
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter().map(move |glyph| (run.font_id, glyph)))
        .filter(|(_, glyph)| glyph.index >= mark_len)
        .map(|(font_id, glyph)| {
            let gap: Pixels = removed
                .iter()
                .filter(|(x, _)| *x < glyph.position.x)
                .map(|(_, advance)| *advance)
                .fold(px(0.), |sum, advance| sum + advance);
            let mut glyph = glyph.clone();
            glyph.position.x -= gap;
            glyph.index = glyph.index - mark_len + row_start;
            (font_id, glyph)
        })
        .collect()
}

/// Where the direction mark's glyphs sit and how wide they are.
fn removed_glyphs(shaped: &LineLayout, mark_len: usize) -> Vec<(Pixels, Pixels)> {
    let glyphs = left_to_right(shaped);
    glyphs
        .iter()
        .enumerate()
        .filter(|(_, glyph)| glyph.index < mark_len)
        .map(|(ix, glyph)| {
            let next_x = glyphs
                .get(ix + 1)
                .map_or(shaped.width, |next| next.position.x);
            (glyph.position.x, (next_x - glyph.position.x).max(px(0.)))
        })
        .collect()
}

/// The glyphs of `layout` from left to right. Shapers hand right-to-left
/// glyphs over in the order of their bytes, right to left.
fn left_to_right(layout: &LineLayout) -> Vec<&ShapedGlyph> {
    let mut glyphs = layout
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter())
        .collect::<Vec<_>>();
    glyphs.sort_by(|a, b| f32::from(a.position.x).total_cmp(&f32::from(b.position.x)));
    glyphs
}

fn removed_width(shaped: &LineLayout, mark_len: usize) -> Pixels {
    removed_glyphs(shaped, mark_len)
        .into_iter()
        .fold(px(0.), |sum, (_, advance)| sum + advance)
}

/// A glyph of a row, measured from the row's left edge.
#[derive(Clone, Copy)]
struct RowGlyph {
    left: Pixels,
    right: Pixels,
    index: usize,
}

impl BidiRows {
    /// The index at `position`, as [`super::WrappedLineLayout::index_for_position`]
    /// and its `closest` variant give it.
    pub(crate) fn index_for_position(
        &self,
        layout: &LineLayout,
        boundaries: &[WrapBoundary],
        position: Point<Pixels>,
        line_height: Pixels,
        closest: bool,
    ) -> Result<usize, usize> {
        let row_ix = (position.y / line_height) as usize;
        // Below its last row, as GPUI answers for any wrapped line.
        let Some(row) = self.rows.get(row_ix) else {
            return Err(0);
        };
        let (glyphs, width) = row_glyphs_at(layout, boundaries, row_ix);
        let (left_edge, right_edge) = if self.rtl {
            (row.range.end, row.range.start)
        } else {
            (row.range.start, row.range.end)
        };
        if position.x < px(0.) {
            return Err(left_edge);
        }
        if position.x >= width {
            return Err(right_edge);
        }
        let Some(ix) = glyphs.iter().rposition(|glyph| glyph.left <= position.x) else {
            return Err(left_edge);
        };
        let glyph = glyphs[ix];
        if !closest {
            return Ok(glyph.index);
        }
        let past_middle = position.x - glyph.left > (glyph.right - glyph.left) / 2.;
        if past_middle != is_rtl_glyph(&glyphs, ix, self.rtl) {
            Ok(cluster_end(&glyphs, glyph.index, row.text_end))
        } else {
            Ok(glyph.index)
        }
    }

    /// Where the caret before `index` sits, as
    /// [`super::WrappedLineLayout::position_for_index`] gives it.
    pub(crate) fn position_for_index(
        &self,
        layout: &LineLayout,
        boundaries: &[WrapBoundary],
        index: usize,
        line_height: Pixels,
    ) -> Option<Point<Pixels>> {
        if index > layout.len {
            return None;
        }
        let row_ix = self
            .rows
            .iter()
            .position(|row| index < row.range.end)
            .unwrap_or(self.rows.len().saturating_sub(1));
        let row = self.rows.get(row_ix)?;
        let (glyphs, width) = row_glyphs_at(layout, boundaries, row_ix);
        let (start_edge, end_edge) = if self.rtl {
            (width, px(0.))
        } else {
            (px(0.), width)
        };
        let containing = glyphs
            .iter()
            .enumerate()
            .filter(|(_, glyph)| glyph.index <= index)
            .max_by_key(|(_, glyph)| glyph.index);
        let x = match containing {
            _ if index >= row.text_end => end_edge,
            Some((ix, glyph)) => {
                let cluster = glyphs.iter().filter(|each| each.index == glyph.index);
                if is_rtl_glyph(&glyphs, ix, self.rtl) {
                    cluster.map(|each| each.right).fold(px(0.), Pixels::max)
                } else {
                    cluster.map(|each| each.left).fold(Pixels::MAX, Pixels::min)
                }
            }
            None => start_edge,
        };
        Some(point(x, line_height * row_ix as f32))
    }
}

/// The glyphs of row `row`, left to right, and the row's width.
fn row_glyphs_at(
    layout: &LineLayout,
    boundaries: &[WrapBoundary],
    row: usize,
) -> (Vec<RowGlyph>, Pixels) {
    let start = row
        .checked_sub(1)
        .and_then(|previous| boundaries.get(previous))
        .copied()
        .unwrap_or(WrapBoundary {
            run_ix: 0,
            glyph_ix: 0,
        });
    let end = boundaries.get(row).copied();
    let glyphs = layout
        .runs
        .iter()
        .enumerate()
        .flat_map(|(run_ix, run)| {
            run.glyphs
                .iter()
                .enumerate()
                .map(move |(glyph_ix, glyph)| (WrapBoundary { run_ix, glyph_ix }, glyph))
        })
        .skip_while(|(at, _)| *at < start)
        .take_while(|(at, _)| end.is_none_or(|end| *at < end))
        .map(|(_, glyph)| glyph)
        .collect::<Vec<_>>();
    let row_left = glyphs.first().map_or(px(0.), |glyph| glyph.position.x);
    let row_right = end.map_or(layout.width, |end| {
        layout.runs[end.run_ix].glyphs[end.glyph_ix].position.x
    });
    let measured = glyphs
        .iter()
        .enumerate()
        .map(|(ix, glyph)| RowGlyph {
            left: glyph.position.x - row_left,
            right: glyphs.get(ix + 1).map_or(row_right, |next| next.position.x) - row_left,
            index: glyph.index,
        })
        .collect();
    (measured, row_right - row_left)
}

/// Whether the glyph at `ix` belongs to a right-to-left run, judged by the
/// order of its neighbours' bytes, or by the paragraph when it stands alone.
fn is_rtl_glyph(glyphs: &[RowGlyph], ix: usize, paragraph_rtl: bool) -> bool {
    let index = glyphs[ix].index;
    if let Some(next) = glyphs[ix + 1..].iter().find(|glyph| glyph.index != index) {
        return next.index < index;
    }
    if let Some(previous) = glyphs[..ix].iter().rev().find(|glyph| glyph.index != index) {
        return previous.index > index;
    }
    paragraph_rtl
}

/// Where the cluster starting at `index` ends.
fn cluster_end(glyphs: &[RowGlyph], index: usize, text_end: usize) -> usize {
    glyphs
        .iter()
        .map(|glyph| glyph.index)
        .filter(|each| *each > index)
        .min()
        .unwrap_or(text_end)
}
