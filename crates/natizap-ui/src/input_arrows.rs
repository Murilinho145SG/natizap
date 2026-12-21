//! The arrow keys of a [`TextInput`], and Home and End. The arrows move the
//! way the text runs on screen: in a paragraph written right to left (Arabic,
//! Hebrew, Persian…), Left goes on through the text and Right back, as on
//! the phone and in every browser; stepping by the text's order instead sent
//! the caret, and a selection grown with Shift, the other way.

use gpui::{Context, Div, InteractiveElement as _, Window};

use crate::TextInput;
use crate::direction::is_right_to_left;
use crate::input_keys::{
    End, Home, Left, Right, SelectLeft, SelectRight, SelectToEnd, SelectToHome, SelectWordLeft,
    SelectWordRight, WordLeft, WordRight,
};
use crate::text_boundary::{next_grapheme, next_word, previous_grapheme, previous_word};

/// Which way through the text an arrow moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Back,
    On,
}

/// The way the Left arrow (`left`) or the Right one moves from `caret` in
/// `text`: as the paragraph holding the caret runs.
fn way(text: &str, caret: usize, left: bool) -> Way {
    let start = text[..caret].rfind('\n').map_or(0, |at| at + 1);
    let end = text[caret..].find('\n').map_or(text.len(), |at| caret + at);
    if left == is_right_to_left(&text[start..end]) {
        Way::On
    } else {
        Way::Back
    }
}

fn grapheme(text: &str, offset: usize, way: Way) -> usize {
    match way {
        Way::Back => previous_grapheme(text, offset),
        Way::On => next_grapheme(text, offset),
    }
}

fn word(text: &str, offset: usize, way: Way) -> usize {
    match way {
        Way::Back => previous_word(text, offset),
        Way::On => next_word(text, offset),
    }
}

impl TextInput {
    /// Listens to the keys this module answers.
    pub(crate) fn arrow_keys(field: Div, cx: &mut Context<Self>) -> Div {
        field
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::select_to_home))
            .on_action(cx.listener(Self::select_to_end))
    }

    fn arrow_way(&self, left: bool) -> Way {
        way(&self.content, self.cursor_offset(), left)
    }

    /// Moves the caret a letter `way`, or onto the selection's edge that
    /// way.
    fn step(&mut self, way: Way, window: &mut Window, cx: &mut Context<Self>) {
        let target = match (self.selected_range.is_empty(), way) {
            (true, _) => grapheme(&self.content, self.cursor_offset(), way),
            (false, Way::Back) => self.selected_range.start,
            (false, Way::On) => self.selected_range.end,
        };
        self.move_to(target, window, cx);
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        self.step(self.arrow_way(true), window, cx);
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        self.step(self.arrow_way(false), window, cx);
    }

    fn word_left(&mut self, _: &WordLeft, window: &mut Window, cx: &mut Context<Self>) {
        let target = word(&self.content, self.cursor_offset(), self.arrow_way(true));
        self.move_to(target, window, cx);
    }

    fn word_right(&mut self, _: &WordRight, window: &mut Window, cx: &mut Context<Self>) {
        let target = word(&self.content, self.cursor_offset(), self.arrow_way(false));
        self.move_to(target, window, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        let target = grapheme(&self.content, self.cursor_offset(), self.arrow_way(true));
        self.select_to(target, window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        let target = grapheme(&self.content, self.cursor_offset(), self.arrow_way(false));
        self.select_to(target, window, cx);
    }

    fn select_word_left(
        &mut self,
        _: &SelectWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = word(&self.content, self.cursor_offset(), self.arrow_way(true));
        self.select_to(target, window, cx);
    }

    fn select_word_right(
        &mut self,
        _: &SelectWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = word(&self.content, self.cursor_offset(), self.arrow_way(false));
        self.select_to(target, window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    fn select_to_home(&mut self, _: &SelectToHome, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(0, window, cx);
    }

    fn select_to_end(&mut self, _: &SelectToEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.content.len(), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{Way, way};

    #[test]
    fn left_goes_on_through_text_written_right_to_left() {
        assert_eq!(way("مرحبا كيف حالك", 4, true), Way::On);
        assert_eq!(way("مرحبا كيف حالك", 4, false), Way::Back);
        assert_eq!(way("hello there", 4, true), Way::Back);
        assert_eq!(way("hello there", 4, false), Way::On);
    }

    #[test]
    fn follows_the_paragraph_holding_the_caret() {
        let text = "hello\nمرحبا";
        assert_eq!(way(text, 2, true), Way::Back);
        assert_eq!(way(text, text.len(), true), Way::On);
        // At the end of the first paragraph, before its line break.
        assert_eq!(way(text, 5, true), Way::Back);
    }
}
