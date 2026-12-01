//! What the window shows beside the side column with no chat open: what
//! to do in the place the rail shows, and the shortcuts that do it.

use gpui::prelude::*;
use gpui::{Div, div, px, rgb, svg};
use natizap_ui::theme::Theme;
use natizap_ui::{Icon, empty_state};

use super::Place;

/// The empty pane for `place`.
pub(super) fn home(place: Place, theme: Theme) -> Div {
    match place {
        Place::Chats => empty_state(
            Icon::Chats,
            "Pick a chat to read it here",
            &[
                (natizap_chats::GO_TO_CHAT, "Go to a chat"),
                (natizap_chats::NEW_CHAT, "Start a new chat"),
            ],
            theme,
        )
        .child(encrypted(theme)),
        Place::Status => empty_state(
            Icon::Status,
            "Pick someone's status to watch it",
            &[],
            theme,
        ),
        Place::Calls => empty_state(Icon::Call, "Pick a call to open its chat", &[], theme),
        Place::Calendar => {
            empty_state(Icon::Calendar, "Pick an event to open its chat", &[], theme)
        }
    }
}

fn encrypted(theme: Theme) -> Div {
    div()
        .pt_4()
        .flex()
        .items_center()
        .gap_1p5()
        .text_size(px(12.5))
        .text_color(rgb(theme.muted))
        .child(
            svg()
                .path(Icon::Lock.path())
                .size(px(13.0))
                .text_color(rgb(theme.muted)),
        )
        .child("End-to-end encrypted")
}
