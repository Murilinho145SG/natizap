//! Selecting the text of messages with the mouse.

use std::ops::Range;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{CursorStyle, Div, MouseButton, SharedString, TextLayout, WeakEntity};

use crate::view::ConversationView;

/// Text selected in one stretch of a message, by dragging over it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Selection {
    /// Which stretch: unique among the texts on screen.
    pub(crate) key: SharedString,
    /// Where the drag started.
    anchor: usize,
    /// What is selected, as a byte range of `text`.
    pub(crate) range: Range<usize>,
    /// The stretch's text.
    pub(crate) text: SharedString,
}

impl Selection {
    /// The selected text, when any is.
    pub(crate) fn selected(&self) -> Option<&str> {
        Some(&self.text[self.range.clone()]).filter(|selected| !selected.is_empty())
    }
}

/// A stretch of text on screen that mouse drags select in.
#[derive(Clone)]
pub(crate) struct TextHit {
    key: SharedString,
    layout: TextLayout,
    text: SharedString,
}

impl TextHit {
    pub(crate) fn new(key: SharedString, layout: TextLayout, text: SharedString) -> Self {
        Self { key, layout, text }
    }
}

/// Makes the texts in `hits`, drawn inside `container`, selectable by
/// dragging; the conversation keeps the selection.
pub(crate) fn selectable(
    container: Div,
    hits: Vec<TextHit>,
    view: &WeakEntity<ConversationView>,
) -> Div {
    if hits.is_empty() {
        return container;
    }
    let hits = Rc::new(hits);
    let (down_hits, down_view) = (hits.clone(), view.clone());
    let view = view.clone();
    container
        .cursor(CursorStyle::IBeam)
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            // Only a press on a character starts a selection.
            let Some((hit, index)) = down_hits
                .iter()
                .find_map(|hit| Some((hit, hit.layout.index_for_position(event.position).ok()?)))
            else {
                return;
            };
            let selection = Selection {
                key: hit.key.clone(),
                anchor: index,
                range: index..index,
                text: hit.text.clone(),
            };
            let _ = down_view.update(cx, |view, cx| view.select_text(Some(selection), cx));
        })
        .on_mouse_move(move |event, _, cx| {
            if event.pressed_button != Some(MouseButton::Left) {
                return;
            }
            let _ = view.update(cx, |view, cx| {
                let Some(mut selection) = view.text_selection().cloned() else {
                    return;
                };
                let Some(hit) = hits.iter().find(|hit| hit.key == selection.key) else {
                    return;
                };
                let index = hit
                    .layout
                    .index_for_position(event.position)
                    .unwrap_or_else(|nearest| nearest)
                    .min(selection.text.len());
                selection.range = selection.anchor.min(index)..selection.anchor.max(index);
                view.select_text(Some(selection), cx);
            });
        })
}
