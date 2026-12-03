//! natizap's mark atop the rail, and the word on the title strip saying
//! how natizap is connected while it is not.

use gpui::prelude::*;
use gpui::{App, Div, div, px, rgb, svg};
use natizap_session::SessionState;
use natizap_ui::theme::Theme;
use natizap_ui::{Icon, Tr as _, window_buttons_clearance};

/// The colour of the dot telling, at a glance, whether natizap is
/// connected, and the word spelling out anything but connected.
fn connection(state: &SessionState, theme: Theme) -> (u32, Option<&'static str>) {
    match state {
        SessionState::Connected => (theme.mint, None),
        SessionState::Starting | SessionState::Reconnecting => (theme.accent, Some("Connecting…")),
        SessionState::Paired => (theme.accent, Some("Syncing chats…")),
        SessionState::AwaitingPairing(_) | SessionState::PairingExpired => {
            (theme.line, Some("Not linked"))
        }
        SessionState::LoggedOut => (theme.alert, Some("Unlinked")),
        SessionState::Failed(_) => (theme.alert, Some("Offline")),
    }
}

/// The mark heading the rail, with the connection's dot at its foot. It
/// sits below macOS's window buttons, which cover the rail's top there.
pub(super) fn mark(state: &SessionState, theme: Theme) -> Div {
    let (dot, _) = connection(state, theme);
    div()
        .mt((window_buttons_clearance() - px(12.0)).max(px(0.0)))
        .mb_1()
        .relative()
        .child(
            svg()
                .path(Icon::Logo.path())
                .size(px(26.0))
                .text_color(rgb(theme.accent)),
        )
        .child(
            div()
                .absolute()
                .right(px(-3.0))
                .bottom(px(-2.0))
                .size(px(9.0))
                .rounded_full()
                .border_2()
                .border_color(rgb(theme.panel))
                .bg(rgb(dot)),
        )
}

/// What the title strip says while natizap is not connected.
pub(super) fn connection_note(state: &SessionState, theme: Theme, cx: &App) -> Option<Div> {
    let (dot, label) = connection(state, theme);
    label.map(|label| {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().size(px(7.0)).rounded_full().bg(rgb(dot)))
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .child(cx.tr(label)),
            )
    })
}
