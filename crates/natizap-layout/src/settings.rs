//! The window page of the settings: how natizap opens.

use gpui::prelude::*;
use gpui::{Context, Entity, FontWeight, Stateful, Window, div, px, rgb, svg};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Icon, Tr as _};

use crate::{Layout, Startup};

/// Chooses how the main window opens: the window page of the settings.
#[derive(Debug)]
pub struct WindowSettings {
    layout: Entity<Layout>,
}

impl WindowSettings {
    /// Shows and changes how `layout` opens the window.
    pub fn new(layout: Entity<Layout>, cx: &mut Context<Self>) -> Self {
        cx.observe(&layout, |_, _, cx| cx.notify()).detach();
        Self { layout }
    }

    /// A way to open, checked when it is the one `chosen`.
    fn choice(startup: Startup, chosen: Startup, cx: &mut Context<Self>) -> Stateful<gpui::Div> {
        let theme = *cx.theme();
        let (label, detail) = text(startup);
        let selected = startup == chosen;
        div()
            .id(startup.key())
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .rounded_lg()
            .cursor_pointer()
            .when(selected, |row| row.bg(rgb(theme.raised)))
            .hover(|row| row.bg(rgb(theme.raised)))
            .on_click(cx.listener(move |settings, _, _, cx| {
                settings
                    .layout
                    .update(cx, |layout, cx| layout.set_startup(startup, cx));
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(cx.tr(label))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(theme.muted))
                            .child(cx.tr(detail)),
                    ),
            )
            .when(selected, |row| {
                row.child(
                    svg()
                        .path(Icon::Check.path())
                        .size(px(16.0))
                        .flex_none()
                        .text_color(rgb(theme.accent)),
                )
            })
    }
}

/// What a way to open is called and does, in English.
fn text(startup: Startup) -> (&'static str, &'static str) {
    match startup {
        Startup::AsLeft => (
            "As it was left",
            "The size it had, maximized or full screen if it was.",
        ),
        Startup::Maximized => (
            "Maximized",
            "Fills the desktop, leaving its panels in view.",
        ),
        Startup::FullScreen => ("Full screen", "Covers the whole screen. F11 leaves it."),
        Startup::FirstSize => (
            "Default size",
            "The size natizap first opened at, every time.",
        ),
    }
}

impl Render for WindowSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let chosen = self.layout.read(cx).startup();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .px_2()
            .py_3()
            .child(
                div()
                    .px_3()
                    .pb_1()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.muted))
                    .child(cx.tr("When natizap opens")),
            )
            .children(Startup::ALL.map(|startup| Self::choice(startup, chosen, cx)))
    }
}
