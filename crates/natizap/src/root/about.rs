//! The settings' About page: natizap's version, whose work it is and the
//! license it comes under. These are the legal notices the AGPL (sections
//! 0 and 5d) has every modified version go on showing.

use gpui::prelude::*;
use gpui::{Context, FontWeight, Window, div, px, rgb, svg};
use natizap_ui::theme::{ActiveTheme as _, DISPLAY_FONT};
use natizap_ui::{Button, ButtonVariant, Icon, Tr as _};

/// Whose work natizap is, as `NOTICE` and the README say it too.
const COPYRIGHT: &str = "Copyright (C) 2026-2027 Murillo Deolino";

/// The source this very version was built from.
const SOURCE: &str = concat!(
    env!("CARGO_PKG_REPOSITORY"),
    "/tree/v",
    env!("CARGO_PKG_VERSION")
);

/// The license's full text, as this version carries it.
const LICENSE: &str = concat!(
    env!("CARGO_PKG_REPOSITORY"),
    "/blob/v",
    env!("CARGO_PKG_VERSION"),
    "/LICENSE"
);

/// Says what natizap is, whose it is and under which license.
#[derive(Debug)]
pub(super) struct AboutPage;

impl Render for AboutPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let link = |id: &'static str, icon: Icon, label: &str, url: &'static str| {
            Button::new(id)
                .icon(icon)
                .label(cx.tr_text(label).to_owned())
                .variant(ButtonVariant::Secondary)
                .on_click(move |_, _, cx| cx.open_url(url))
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .px_5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        svg()
                            .path(Icon::Logo.path())
                            .size(px(40.0))
                            .flex_none()
                            .text_color(rgb(theme.accent)),
                    )
                    .child(
                        div()
                            .child(
                                div()
                                    .font_family(DISPLAY_FONT)
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::BOLD)
                                    .child("natizap"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgb(theme.muted))
                                    .child(env!("CARGO_PKG_VERSION")),
                            ),
                    ),
            )
            .child(COPYRIGHT)
            .child(div().text_color(rgb(theme.muted)).child(cx.tr(
                "natizap is free software: you may share it and change it under the GNU Affero \
                 General Public License, version 3 or later. It comes with no warranty.",
            )))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(link("about-source", Icon::Link, "Source code", SOURCE))
                    .child(link("about-license", Icon::File, "License", LICENSE)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::COPYRIGHT;

    #[test]
    fn every_notice_names_the_same_copyright() {
        for (file, text) in [
            ("NOTICE", include_str!("../../../../NOTICE")),
            ("README.md", include_str!("../../../../README.md")),
        ] {
            assert!(text.contains(COPYRIGHT), "{file} lacks {COPYRIGHT:?}");
        }
    }
}
