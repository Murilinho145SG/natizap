//! The title bar's word that Do Not Disturb holds, and until when; a
//! click turns it off.

use gpui::prelude::*;
use gpui::{Context, Entity, Window, div, px, rgb, svg};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Icon, Tooltip, Tr as _};

use super::{Focus, until_text};

/// Shows, while Do Not Disturb holds, that it does.
#[derive(Debug)]
pub struct FocusBadge {
    focus: Entity<Focus>,
}

impl FocusBadge {
    /// Follows `focus`.
    pub fn new(focus: Entity<Focus>, cx: &mut Context<Self>) -> Self {
        cx.observe(&focus, |_, _, cx| cx.notify()).detach();
        Self { focus }
    }
}

impl Render for FocusBadge {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.focus.read(cx);
        if !focus.is_on() {
            return div();
        }
        let theme = *cx.theme();
        let label = match focus.ends() {
            Some(ends) => until_text(ends, &|text| cx.tr(text)),
            None => cx.tr("Do not disturb").to_owned(),
        };
        div().child(
            div()
                .id("focus-badge")
                .flex()
                .items_center()
                .gap_1p5()
                .px_2p5()
                .py_1()
                .rounded(theme.capsule())
                .border_1()
                .border_color(rgb(theme.line))
                .text_size(px(12.5))
                .cursor_pointer()
                .hover(|badge| badge.bg(rgb(theme.raised)))
                .tooltip(Tooltip::text("Turn off Do not disturb"))
                .on_click(cx.listener(|badge, _, _, cx| {
                    badge.focus.update(cx, Focus::turn_off);
                }))
                .child(
                    svg()
                        .path(Icon::Moon.path())
                        .size(px(12.0))
                        .text_color(rgb(theme.accent)),
                )
                .child(label),
        )
    }
}
