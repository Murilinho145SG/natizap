//! The title bar's wordmark, which also says whether natizap is connected.

use gpui::prelude::*;
use gpui::{App, Div, FontWeight, div, px, rgb};
use natizap_session::SessionState;
use natizap_ui::Tr as _;
use natizap_ui::theme::{DISPLAY_FONT, Theme};

/// The app name with a dot that tells, at a glance, whether natizap is
/// connected; anything but connected is spelled out next to it.
pub(super) fn wordmark(state: &SessionState, theme: Theme, cx: &App) -> Div {
    let (dot, label) = match state {
        SessionState::Connected => (theme.mint, None),
        SessionState::Starting | SessionState::Reconnecting => (theme.accent, Some("Connecting…")),
        SessionState::Paired => (theme.accent, Some("Syncing chats…")),
        SessionState::AwaitingPairing(_) | SessionState::PairingExpired => {
            (theme.line, Some("Not linked"))
        }
        SessionState::LoggedOut => (theme.alert, Some("Unlinked")),
        SessionState::Failed(_) => (theme.alert, Some("Offline")),
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .font_family(DISPLAY_FONT)
                .font_weight(FontWeight::BOLD)
                .text_size(px(17.0))
                .child("natizap"),
        )
        .child(div().size(px(7.0)).rounded_full().bg(rgb(dot)))
        .children(label.map(|label| {
            div()
                .text_size(px(12.5))
                .text_color(rgb(theme.muted))
                .child(cx.tr(label))
        }))
}
