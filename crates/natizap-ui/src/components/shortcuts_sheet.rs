//! Every keyboard shortcut, under its feature's heading, for people to
//! learn them.

use gpui::prelude::*;
use gpui::{Div, FontWeight, div, px, rgb};

use crate::hotkeys::HotkeyGroup;
use crate::theme::{DISPLAY_FONT, Theme};

/// The sheet listing `groups`' shortcuts, each with its keys as keycaps,
/// in two columns so it fits a window's height. Put it in a
/// [`dialog`](crate::dialog) to show it over the window.
#[must_use]
pub fn shortcuts_sheet(groups: &[HotkeyGroup], theme: Theme) -> Div {
    let sizes: Vec<usize> = groups
        .iter()
        .map(|group| group.listed().count() + 1)
        .collect();
    let split = balanced_split(&sizes);
    let column = |groups: &[HotkeyGroup]| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_5()
            .children(groups.iter().map(|group| group_list(group, theme)))
    };
    div()
        .w(px(760.0))
        .p_6()
        .flex()
        .flex_col()
        .gap_5()
        .rounded_xl()
        .bg(rgb(theme.panel))
        .map(|surface| theme.glass(surface))
        .child(
            div()
                .font_family(DISPLAY_FONT)
                .font_weight(FontWeight::BOLD)
                .text_size(px(18.0))
                .text_color(rgb(theme.text))
                .child("Keyboard shortcuts"),
        )
        .child(
            div()
                .flex()
                .gap_10()
                .child(column(&groups[..split]))
                .child(column(&groups[split..])),
        )
}

/// One group: its heading, then a row per shortcut.
fn group_list(group: &HotkeyGroup, theme: Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .pb_1()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme.muted))
                .child(group.title()),
        )
        .children(group.listed().map(|hotkey| {
            div()
                .h(px(32.0))
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    div()
                        .truncate()
                        .text_size(px(14.0))
                        .text_color(rgb(theme.text))
                        .child(hotkey.what()),
                )
                .child(keycaps(&hotkey.shortcut().parts(), theme))
        }))
}

/// Where to cut groups of `sizes` rows into two columns, keeping them
/// whole, so the columns are as even as can be.
fn balanced_split(sizes: &[usize]) -> usize {
    let total: usize = sizes.iter().sum();
    let mut above = 0;
    (0..=sizes.len())
        .min_by_key(|&cut| {
            let left = above;
            if let Some(size) = sizes.get(cut) {
                above += size;
            }
            left.abs_diff(total - left)
        })
        .unwrap_or(0)
}

fn keycaps(parts: &[String], theme: Theme) -> Div {
    div().flex().gap_1().children(parts.iter().map(|part| {
        div()
            .min_w(px(24.0))
            .h(px(24.0))
            .px_1p5()
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .bg(rgb(theme.raised))
            .border_1()
            .border_color(rgb(theme.line))
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(theme.text))
            .child(part.clone())
    }))
}

#[cfg(test)]
mod tests {
    use super::balanced_split;

    #[test]
    fn splits_groups_into_even_columns() {
        // 12 rows against 6 is as even as whole groups allow.
        assert_eq!(balanced_split(&[5, 7, 2, 4]), 2);
        assert_eq!(balanced_split(&[3, 3]), 1);
        assert_eq!(balanced_split(&[]), 0);
    }
}
