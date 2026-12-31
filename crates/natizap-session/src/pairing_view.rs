use gpui::prelude::*;
use gpui::{
    App, Context, Div, Entity, FontWeight, SharedString, Window, div, px, relative, rgb, svg,
};
use natizap_ui::theme::{ActiveTheme as _, DISPLAY_FONT, Theme};
use natizap_ui::{Icon, Tr as _, fill};

use crate::{QrMatrix, Session, SessionError, SessionState};

/// Side length of the rendered QR code, quiet zone excluded.
const QR_SIZE: f32 = 264.0;
/// Light border around the code; scanners need it to find the edges.
const QR_QUIET_ZONE: f32 = 20.0;

/// The screen shown until the session is connected: progress, the pairing QR
/// code, or why the session stopped with a way to try again.
#[derive(Debug)]
pub struct PairingView {
    session: Entity<Session>,
}

impl PairingView {
    /// Creates a view that re-renders whenever `session` changes.
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        Self { session }
    }
}

impl Render for PairingView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let body = match self.session.read(cx).state() {
            SessionState::AwaitingPairing(qr) => pairing(qr, theme, cx),
            SessionState::Starting => notice(cx.tr("Connecting…"), cx.tr("Reaching WhatsApp."), theme),
            SessionState::Paired => notice(
                cx.tr("Linked"),
                cx.tr("Bringing your chats over from your phone…"),
                theme,
            ),
            SessionState::Connected => notice(cx.tr("Connected"), cx.tr("Opening your chats…"), theme),
            SessionState::Reconnecting => notice(
                cx.tr("Reconnecting…"),
                cx.tr("The connection dropped. natizap keeps trying."),
                theme,
            ),
            SessionState::PairingExpired => notice(
                cx.tr("The code expired"),
                cx.tr("Codes refresh for a few minutes, then stop until you ask for a new one."),
                theme,
            )
            .child(Self::restart_button(cx.tr("Show a new code"), cx)),
            SessionState::LoggedOut => notice(
                cx.tr("This computer was unlinked"),
                cx.tr(
                    "It was removed from Linked devices on your phone. Link it again to keep using natizap.",
                ),
                theme,
            )
            .child(Self::restart_button(cx.tr("Link again"), cx)),
            SessionState::Failed(error) => notice(
                cx.tr("natizap could not connect"),
                failure(error, cx),
                theme,
            )
            .child(Self::restart_button(cx.tr("Try again"), cx)),
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p_8()
            .bg(rgb(theme.pane))
            .text_color(rgb(theme.text))
            .child(
                // One sheet of glass in the middle of the window.
                div()
                    .px_10()
                    .py_8()
                    .rounded(theme.corner(28.0))
                    .bg(rgb(theme.panel))
                    .map(|sheet| theme.glass(sheet))
                    .child(body),
            )
    }
}

impl PairingView {
    fn restart_button(label: &'static str, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        div()
            .id("restart")
            .mt_2()
            .px_5()
            .py_2p5()
            .rounded(theme.capsule())
            .bg(rgb(theme.accent))
            .text_color(rgb(theme.accent_ink))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|style| style.opacity(0.9))
            .on_click(cx.listener(|this, _, _, cx| {
                this.session.update(cx, Session::restart);
            }))
            .child(label)
    }
}

fn notice(title: &'static str, detail: impl Into<SharedString>, theme: Theme) -> Div {
    div()
        .max_w(px(420.0))
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .text_center()
        .child(heading(title).text_size(px(24.0)))
        .child(div().text_color(rgb(theme.muted)).child(detail.into()))
}

fn heading(text: &'static str) -> Div {
    div()
        .font_family(DISPLAY_FONT)
        .font_weight(FontWeight::BOLD)
        .child(text)
}

/// Why the session stopped, as the user reads it.
fn failure(error: &SessionError, cx: &App) -> String {
    match error {
        SessionError::Start(_) => error.to_string(),
        SessionError::Qr(_) => cx
            .tr("WhatsApp sent a pairing code that cannot be shown as a QR code.")
            .to_owned(),
        SessionError::Pairing(reason) => {
            fill(cx.tr("Linking failed: {reason}"), &[("reason", reason)])
        }
        SessionError::NoMultiDevice => cx
            .tr("The phone's WhatsApp does not support linked devices. Update it and try again.")
            .to_owned(),
        SessionError::Replaced => cx
            .tr("This account was opened in another natizap instance.")
            .to_owned(),
        SessionError::Outdated => cx
            .tr("WhatsApp rejected this client version. natizap needs an update.")
            .to_owned(),
        SessionError::Refused(reason) => fill(
            cx.tr("WhatsApp refused the connection: {reason}"),
            &[("reason", reason)],
        ),
        SessionError::TemporarilyBanned { expires_in } => fill(
            cx.tr("The account is temporarily banned for {minutes} min."),
            &[("minutes", &expires_in.as_secs().div_ceil(60).to_string())],
        ),
    }
}

fn pairing(qr: &QrMatrix, theme: Theme, cx: &App) -> Div {
    let steps = [
        cx.tr("Open WhatsApp on your phone"),
        cx.tr("Go to Settings, then Linked devices"),
        cx.tr("Tap Link a device and point the camera here"),
    ];
    div()
        .flex()
        .items_center()
        .gap(px(56.0))
        .child(
            // Free to shrink and wrap: the text runs longer in some
            // languages than in English, and must not slide under the code.
            div()
                .flex_1()
                .min_w_0()
                .max_w(px(380.0))
                .flex()
                .flex_col()
                .gap_6()
                .child(
                    heading(cx.tr("Link natizap to your phone"))
                        .text_size(px(32.0))
                        .line_height(relative(1.1)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .children(steps.iter().enumerate().map(|(index, step)| {
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .size(px(26.0))
                                        .flex_none()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded_full()
                                        .bg(rgb(theme.raised))
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme.accent))
                                        .child((index + 1).to_string()),
                                )
                                .child(div().flex_1().min_w_0().child(*step))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .pt_2()
                        .text_size(px(13.0))
                        .text_color(rgb(theme.muted))
                        .child(
                            svg()
                                .path(Icon::Lock.path())
                                .size(px(14.0))
                                .flex_none()
                                .mt(px(2.0))
                                .text_color(rgb(theme.muted)),
                        )
                        .child(div().flex_1().min_w_0().child(cx.tr(
                            "Messages stay end-to-end encrypted and are kept on this computer.",
                        ))),
                ),
        )
        .child(qr_code(qr, theme))
}

#[expect(
    clippy::cast_precision_loss,
    reason = "QR codes are at most 177 modules wide, exactly representable in f32"
)]
fn qr_code(qr: &QrMatrix, theme: Theme) -> Div {
    let module = px(QR_SIZE / qr.width() as f32);
    // The code is always dark on white, whatever the theme: a light
    // theme's deepest surface is a pale grey phones cannot read.
    let ink = if theme.is_light() {
        theme.text
    } else {
        theme.deep
    };
    div()
        .flex_none()
        .p(px(QR_QUIET_ZONE))
        .bg(rgb(0xff_ff_ff))
        .rounded(theme.corner(16.0))
        .children(qr.rows().map(|row| {
            div().flex().children(
                row.iter()
                    .map(|&dark| div().size(module).when(dark, |m| m.bg(rgb(ink)))),
            )
        }))
}
