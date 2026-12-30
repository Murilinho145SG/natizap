//! Message text ready to draw, for every feature that shows some: its
//! markup split into prose and code blocks, and the styled runs of each.
//! What a click on a link does is each feature's own.

use std::ops::Range;

use gpui::{
    FontStyle, FontWeight, SharedString, StrikethroughStyle, TextRun, UnderlineStyle, px, rgb, rgba,
};
use natizap_protocol::Mark;
use natizap_ui::theme::{MONO_FONT, Theme, base_font};

/// A part of a text, drawn on its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// Running text.
    Prose {
        /// Where it starts in the whole text, in bytes.
        start: usize,
        /// The text, without the line breaks around it.
        text: SharedString,
        /// Its marks, as byte ranges of `text`.
        marks: Vec<(Range<usize>, Mark)>,
    },
    /// A block of code.
    Code(SharedString),
}

/// `text`, styled by `marks`, as running text and code blocks, top to
/// bottom.
#[must_use]
pub fn blocks(text: &str, marks: &[(Range<usize>, Mark)]) -> Vec<Block> {
    let mut code: Vec<_> = marks
        .iter()
        .filter(|(_, mark)| *mark == Mark::CodeBlock)
        .map(|(range, _)| range.clone())
        .collect();
    code.sort_by_key(|range| range.start);
    let mut blocks = Vec::new();
    let mut from = 0;
    for block in code {
        blocks.extend(prose(text, marks, from..block.start));
        from = block.end;
        blocks.push(Block::Code(text[block].to_owned().into()));
    }
    blocks.extend(prose(text, marks, from..text.len()));
    blocks
}

/// The running text in `range`, or nothing when it is only line breaks.
fn prose(text: &str, marks: &[(Range<usize>, Mark)], range: Range<usize>) -> Option<Block> {
    let slice = &text[range.clone()];
    let start = range.start + (slice.len() - slice.trim_start_matches('\n').len());
    let end = range.end - (slice.len() - slice.trim_end_matches('\n').len());
    (start < end).then(|| Block::Prose {
        start,
        text: text[start..end].to_owned().into(),
        marks: marks
            .iter()
            .filter(|(mark, _)| mark.start < end && mark.end > start)
            .map(|(range, mark)| {
                let clipped = range.start.max(start) - start..range.end.min(end) - start;
                (clipped, *mark)
            })
            .collect(),
    })
}

/// What lights a stretch of text up, besides its marks.
#[derive(Debug, Clone, Default)]
pub struct Lit<'a> {
    /// The text selected in it.
    pub selected: Option<Range<usize>>,
    /// The link the pointer rests on.
    pub hovered: Option<Range<usize>>,
    /// What a search found in it.
    pub found: &'a [Range<usize>],
    /// Whether the search is on this message.
    pub current: bool,
}

/// One text run per stretch of `len` bytes that `marks` style alike, with
/// the selected text behind a highlight, the hovered link lit up and what
/// a search found marked.
#[must_use]
pub fn runs(
    len: usize,
    marks: &[(Range<usize>, Mark)],
    lit: &Lit<'_>,
    theme: Theme,
) -> Vec<TextRun> {
    let selected = lit.selected.clone().filter(|range| !range.is_empty());
    let hovered = lit.hovered.clone().filter(|range| !range.is_empty());
    let mut edges: Vec<usize> = marks
        .iter()
        .flat_map(|(range, _)| [range.start, range.end])
        .chain(selected.iter().flat_map(|range| [range.start, range.end]))
        .chain(hovered.iter().flat_map(|range| [range.start, range.end]))
        .chain(lit.found.iter().flat_map(|range| [range.start, range.end]))
        .chain([0, len])
        .filter(|&edge| edge <= len)
        .collect();
    edges.sort_unstable();
    edges.dedup();
    edges
        .windows(2)
        .map(|edge| {
            let covering = marks
                .iter()
                .filter(|(range, _)| range.start <= edge[0] && range.end >= edge[1])
                .map(|(_, mark)| *mark);
            let mut run = run(edge[1] - edge[0], covering, theme);
            let covers = |range: &Range<usize>| range.start <= edge[0] && range.end >= edge[1];
            if lit.found.iter().any(covers) {
                // The message the search is on stands out from the others
                // holding the same words.
                let alpha = if lit.current { 0xb0 } else { 0x48 };
                run.background_color = Some(rgba((theme.accent << 8) | alpha).into());
                if lit.current {
                    run.color = rgb(theme.accent_ink).into();
                }
            }
            if hovered
                .as_ref()
                .is_some_and(|range| range.start <= edge[0] && range.end >= edge[1])
            {
                run.color = rgb(theme.accent).into();
                run.background_color = Some(rgba((theme.accent << 8) | 0x24).into());
            }
            if selected
                .as_ref()
                .is_some_and(|range| range.start <= edge[0] && range.end >= edge[1])
            {
                run.background_color = Some(theme.selection.into());
            }
            run
        })
        .collect()
}

fn run(len: usize, marks: impl Iterator<Item = Mark>, theme: Theme) -> TextRun {
    let mut font = base_font();
    let mut run = TextRun {
        len,
        font: font.clone(),
        color: rgb(theme.text).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    for mark in marks {
        match mark {
            Mark::Bold => font.weight = FontWeight::BOLD,
            Mark::Italic => font.style = FontStyle::Italic,
            Mark::Strikethrough => {
                run.strikethrough = Some(StrikethroughStyle {
                    thickness: px(1.0),
                    color: None,
                });
            }
            Mark::Code | Mark::CodeBlock => {
                font.family = MONO_FONT.into();
                run.background_color = Some(rgb(theme.deep).into());
            }
            Mark::Quote => run.color = rgb(theme.muted).into(),
            Mark::Mention => {
                run.color = rgb(theme.link).into();
                font.weight = FontWeight::SEMIBOLD;
            }
            Mark::Link(_) => {
                run.color = rgb(theme.link).into();
                run.underline = Some(UnderlineStyle {
                    thickness: px(1.0),
                    color: None,
                    wavy: false,
                });
            }
        }
    }
    run.font = font;
    run
}

#[cfg(test)]
mod tests {
    use natizap_protocol::{LinkKind, Marked};

    use super::*;

    #[test]
    fn sets_code_apart_from_the_text_around_it() {
        let marked = Marked::parse("see\n```let a;```\nat www.natizap.dev");
        let [
            Block::Prose { text: first, .. },
            Block::Code(code),
            Block::Prose { start, text, marks },
        ] = &blocks(&marked.text, &marked.marks)[..]
        else {
            panic!("not text, code and text");
        };
        assert_eq!((first.as_ref(), code.as_ref()), ("see", "let a;"));
        assert_eq!(text.as_ref(), "at www.natizap.dev");
        assert_eq!(&marked.text[*start..], text.as_ref());
        assert_eq!(marks[..], [(3..18, Mark::Link(LinkKind::Web))]);
    }

    #[test]
    fn splits_text_where_its_styles_change() {
        let theme = natizap_ui::theme::GRAPHITE;
        let marks = [(0..4, Mark::Bold), (2..8, Mark::Link(LinkKind::Web))];
        let runs: Vec<(usize, bool, bool)> = runs(10, &marks, &Lit::default(), theme)
            .iter()
            .map(|run| {
                (
                    run.len,
                    run.font.weight == FontWeight::BOLD,
                    run.underline.is_some(),
                )
            })
            .collect();
        assert_eq!(
            runs,
            [
                (2, true, false),
                (2, true, true),
                (4, false, true),
                (2, false, false)
            ]
        );
    }

    #[test]
    fn lights_up_only_the_hovered_link() {
        let theme = natizap_ui::theme::GRAPHITE;
        let marks = [
            (0..4, Mark::Link(LinkKind::Web)),
            (6..10, Mark::Link(LinkKind::Web)),
        ];
        let hovering = Lit {
            hovered: Some(6..10),
            ..Lit::default()
        };
        let lit: Vec<(usize, bool)> = runs(10, &marks, &hovering, theme)
            .iter()
            .map(|run| (run.len, run.background_color.is_some()))
            .collect();
        assert_eq!(lit, [(4, false), (2, false), (4, true)]);
    }

    #[test]
    fn marks_what_a_search_found() {
        let theme = natizap_ui::theme::GRAPHITE;
        let found = [Range { start: 2, end: 5 }];
        let searching = Lit {
            found: &found,
            ..Lit::default()
        };
        let marked: Vec<(usize, bool)> = runs(8, &[], &searching, theme)
            .iter()
            .map(|run| (run.len, run.background_color.is_some()))
            .collect();
        assert_eq!(marked, [(2, false), (3, true), (3, false)]);
    }
}
