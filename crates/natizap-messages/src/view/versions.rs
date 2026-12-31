//! What an edited message said before, when natizap was asked to keep it.

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, FontWeight, SharedString, Window, div, px, rgb};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Tr as _, dialog};

use super::ConversationView;
use super::info::time;
use crate::items::Bubble;
use crate::store::Version;

/// The message whose earlier versions show.
#[derive(Debug, Clone)]
pub(super) struct Versions {
    id: SharedString,
    /// What it says now.
    now: Option<String>,
    /// What it said, oldest first; empty while it is read.
    before: Vec<Version>,
}

impl ConversationView {
    /// Shows what `bubble` said before it was edited.
    pub(crate) fn show_versions(&mut self, bubble: &Bubble, cx: &mut Context<Self>) {
        let id = bubble.id.clone();
        self.versions = Some(Versions {
            id: id.clone(),
            now: bubble.source_text.clone(),
            before: Vec::new(),
        });
        let reading = self.log.read(cx).message_versions(self.pane, &id, cx);
        cx.spawn(async move |this, cx| {
            let before = reading.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(versions) = this.versions.as_mut().filter(|shown| shown.id == id) {
                    versions.before = before;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// The dialog listing them, newest first, while open.
    pub(super) fn versions_dialog(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let versions = self.versions.as_ref()?;
        let theme = *cx.theme();
        let current = versions
            .now
            .clone()
            .map(|text| version(cx.tr("Now").into(), text, theme));
        let before = versions
            .before
            .iter()
            .rev()
            .map(|before| version(time(before.written_at).into(), before.text.clone(), theme));
        let panel = div()
            .id("message-versions")
            .occlude()
            .w(px(420.0))
            .max_h(px(520.0))
            .overflow_y_scroll()
            .p_5()
            .flex()
            .flex_col()
            .gap_4()
            .rounded(theme.corner(12.0))
            .bg(rgb(theme.panel))
            .map(|surface| theme.glass(surface))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(16.0))
                    .text_color(rgb(theme.text))
                    .child(cx.tr("Earlier versions")),
            )
            .children(current)
            .children(before);
        let view = cx.weak_entity();
        let close = move |_: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |this, cx| {
                this.versions = None;
                cx.notify();
            });
        };
        Some(dialog(window, panel, close, theme).into_any_element())
    }
}

/// What the message said, under when it started to.
fn version(when: SharedString, text: String, theme: Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(12.5))
                .text_color(rgb(theme.muted))
                .child(when),
        )
        .child(
            div()
                .px_3()
                .py_2()
                .rounded(theme.corner(8.0))
                .bg(rgb(theme.raised))
                .text_size(px(13.5))
                .text_color(rgb(theme.text))
                .child(text),
        )
}
