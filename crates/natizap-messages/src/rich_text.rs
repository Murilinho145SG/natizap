//! Message text on screen: its markup styled, its code blocks set apart and
//! its links, email addresses and phone numbers clickable.

use std::collections::HashMap;
use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClipboardItem, ElementId, InteractiveText, SharedString, StyledText,
    WeakEntity, Window, div,
};
use natizap_markup::{Block, Lit, blocks, runs};
use natizap_protocol::{ChatId, LinkKind, Mark};
use natizap_ui::theme::Theme;
use natizap_ui::{code_block, is_right_to_left};

use crate::items::Text;
use crate::selection::TextHit;
use crate::text_search::{Case, occurrences};
use crate::view::{ChatRequested, ConversationView, ProfileRequested};

/// The link under the pointer, drawn lit up so it reads as clickable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HoveredLink {
    /// Which stretch of text holds it.
    key: SharedString,
    /// The link, as a byte range of the stretch.
    range: Range<usize>,
}

impl HoveredLink {
    /// Whether the link is in the text stretch `key`.
    pub(crate) fn is_in(&self, key: &str) -> bool {
        self.key == key
    }
}

/// What the texts on screen show lit: the selected text, the link the
/// pointer rests on, and what a search found.
#[derive(Debug, Clone, Default)]
pub(crate) struct TextFocus {
    /// The selected byte range of each message's text, by message.
    pub(crate) selected: HashMap<SharedString, Range<usize>>,
    pub(crate) hovered_link: Option<HoveredLink>,
    pub(crate) found: Option<Found>,
    /// Messages are being chosen: a click marks one, so neither text
    /// selection nor the buttons shown under the pointer apply.
    pub(crate) choosing: bool,
}

/// A search in the open conversation, lit in every message holding it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) query: SharedString,
    pub(crate) case: Case,
    /// The message the search is on, lit stronger than the rest.
    pub(crate) current: Option<SharedString>,
}

/// `text` as paragraphs and code blocks, top to bottom, and the stretches
/// that can be selected. `id` must be unique among the bubbles on screen;
/// `selection` is shown where it falls.
pub(crate) fn rich_text(
    id: &str,
    text: &Text,
    view: &WeakEntity<ConversationView>,
    focus: &TextFocus,
    theme: Theme,
) -> (AnyElement, Vec<TextHit>) {
    let shown = Shown { id, view, focus };
    let mut blocks = blocks(&text.text, &text.marks);
    // Plain text stays a bare text element: wrapped in a column, the
    // bubble's wrapping row squeezes it to one letter per line.
    if let [Block::Prose { .. }] = blocks.as_slice()
        && let Some(Block::Prose {
            start,
            text: words,
            marks,
        }) = blocks.pop()
    {
        let (element, hit) = shown.prose(0, text, start, words, &marks, theme);
        return (element, vec![hit]);
    }
    let mut hits = Vec::new();
    let mut column = div().w_full().flex().flex_col().gap_1p5();
    for (index, block) in blocks.into_iter().enumerate() {
        match block {
            Block::Prose {
                start,
                text: words,
                marks,
            } => {
                let (element, hit) = shown.prose(index, text, start, words, &marks, theme);
                column = column.child(element);
                hits.push(hit);
            }
            Block::Code(code) => column = column.child(code_block(code, theme)),
        }
    }
    (column.into_any_element(), hits)
}

/// What every stretch of one message's text is drawn with.
struct Shown<'a> {
    id: &'a str,
    view: &'a WeakEntity<ConversationView>,
    focus: &'a TextFocus,
}

impl Shown<'_> {
    /// The stretch `shown` of `text`, starting at its byte `start`, with
    /// its `marks`, styled.
    fn prose(
        &self,
        index: usize,
        text: &Text,
        start: usize,
        shown: SharedString,
        marks: &[(Range<usize>, Mark)],
        theme: Theme,
    ) -> (AnyElement, TextHit) {
        let end = start + shown.len();
        let key: SharedString = format!("{}-text-{index}", self.id).into();
        let selected = self.focus.selected.get(self.id).map(|selected| {
            selected.start.clamp(start, end) - start..selected.end.clamp(start, end) - start
        });
        let hovered = self
            .focus
            .hovered_link
            .as_ref()
            .filter(|hovered| hovered.key == key)
            .map(|hovered| hovered.range.clone());
        let (found, current) = self.focus.found.as_ref().map_or_else(
            || (Vec::new(), false),
            |found| {
                (
                    occurrences(&shown, &found.query, found.case),
                    found.current.as_deref() == Some(self.id),
                )
            },
        );
        let lit = Lit {
            selected,
            hovered,
            found: &found,
            current,
        };
        let runs = runs(shown.len(), marks, &lit, theme);
        let (ranges, targets) = targets(text, &shown, marks, start..end);
        let view = self.view.clone();
        let rtl = is_right_to_left(&shown);
        let styled = StyledText::new(shown.clone()).with_runs(runs);
        let hit = TextHit::new(
            self.id.to_owned().into(),
            start,
            styled.layout().clone(),
            shown,
        );
        let (hover_view, hover_key, hover_ranges) = (view.clone(), key.clone(), ranges.clone());
        let element = InteractiveText::new(ElementId::Name(key), styled)
            .on_click(
                ranges,
                move |clicked, _: &mut Window, cx: &mut App| match targets.get(clicked) {
                    Some(Target::Link(kind, target)) => open(*kind, target, &view, cx),
                    Some(Target::Profile(request)) => {
                        let request = request.clone();
                        let _ = view.update(cx, |_, cx| cx.emit(request));
                    }
                    None => {}
                },
            )
            .on_hover(move |index, _, _, cx| {
                let link = index.and_then(|index| {
                    hover_ranges
                        .iter()
                        .find(|range| range.contains(&index))
                        .map(|range| HoveredLink {
                            key: hover_key.clone(),
                            range: range.clone(),
                        })
                });
                let key = hover_key.clone();
                let _ = hover_view.update(cx, |view, cx| view.hover_link(&key, link, cx));
            });
        // Text written right to left reads from the bubble's right edge, as
        // on the phone.
        let element = if rtl {
            div().text_right().child(element).into_any_element()
        } else {
            element.into_any_element()
        };
        (element, hit)
    }
}

/// What can be clicked in `shown`, the stretch `within` of `text` with its
/// `marks`: its links and mentions, where each stands in `shown`.
fn targets(
    text: &Text,
    shown: &str,
    marks: &[(Range<usize>, Mark)],
    within: Range<usize>,
) -> (Vec<Range<usize>>, Vec<Target>) {
    let (start, end) = (within.start, within.end);
    let mut targets: Vec<(Range<usize>, Target)> = marks
        .iter()
        .filter_map(|(range, mark)| match mark {
            Mark::Link(kind) => Some((
                range.clone(),
                Target::Link(*kind, kind.target(&shown[range.clone()])),
            )),
            _ => None,
        })
        .collect();
    targets.extend(
        text.mentions
            .iter()
            .filter(|(range, _)| start <= range.start && range.end <= end)
            .map(|(range, mentioned)| {
                let local = range.start - start..range.end - start;
                let request = ProfileRequested {
                    chat: mentioned.profile.clone(),
                    seen_as: mentioned.profile.clone(),
                    title: shown[local.start + 1..local.end]
                        .trim_start_matches('~')
                        .trim()
                        .to_owned()
                        .into(),
                    verified: false,
                };
                (local, Target::Profile(request))
            }),
    );
    targets.into_iter().unzip()
}

/// What clicking a stretch of text does.
enum Target {
    /// Opens a link, written as its address.
    Link(LinkKind, String),
    /// Shows the profile of someone mentioned.
    Profile(ProfileRequested),
}

fn open(kind: LinkKind, target: &str, view: &WeakEntity<ConversationView>, cx: &mut App) {
    match kind {
        LinkKind::Web | LinkKind::Email => cx.open_url(target),
        LinkKind::TaxId => cx.write_to_clipboard(ClipboardItem::new_string(target.to_owned())),
        LinkKind::Phone => {
            let phone = ChatId::new(&format!("{target}@s.whatsapp.net"));
            let _ = view.update(cx, |_, cx| {
                cx.emit(ChatRequested {
                    person: phone,
                    title: None,
                });
            });
        }
    }
}
