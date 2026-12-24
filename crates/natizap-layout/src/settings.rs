//! The window page of the settings: how natizap opens.

use gpui::prelude::*;
use gpui::{
    Context, Div, Entity, FontWeight, Pixels, Stateful, Window, WindowBounds, div, px, rgb, svg,
};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Button, ButtonVariant, Icon, Submitted, TextInput, Tr as _};

use crate::startup::{sized, typed};
use crate::{Layout, Startup};

/// How wide a field of the custom size is: four digits, with room.
const FIELD_WIDTH: Pixels = px(88.0);

/// Chooses how the main window opens: the window page of the settings.
#[derive(Debug)]
pub struct WindowSettings {
    layout: Entity<Layout>,
    /// Where the custom size is typed.
    width: Entity<TextInput>,
    height: Entity<TextInput>,
}

impl WindowSettings {
    /// Shows and changes how `layout` opens the window.
    pub fn new(layout: Entity<Layout>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&layout, |_, _, cx| cx.notify()).detach();
        let width = cx.new(|cx| TextInput::new("Width", cx));
        let height = cx.new(|cx| TextInput::new("Height", cx));
        for field in [&width, &height] {
            cx.subscribe_in(field, window, |settings, _, _: &Submitted, window, cx| {
                settings.apply_custom(window, cx);
            })
            .detach();
        }
        let settings = Self {
            layout,
            width,
            height,
        };
        settings.fill_fields(window, cx);
        settings
    }

    /// Writes the custom size in the fields.
    fn fill_fields(&self, window: &mut Window, cx: &mut Context<Self>) {
        let size = self.layout.read(cx).custom_size();
        for (field, pixels) in [(&self.width, size.width), (&self.height, size.height)] {
            let text = f32::from(pixels).round().to_string();
            field.update(cx, |field, cx| {
                field.replace(0..field.text().len(), &text, window, cx);
            });
        }
    }

    /// Keeps the size typed and gives it to the window now, unless it fills
    /// the screen; fields holding no size go back to the one kept.
    fn apply_custom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let custom = typed(self.width.read(cx).text(), self.height.read(cx).text());
        if let Some(custom) = custom {
            self.layout
                .update(cx, |layout, cx| layout.set_custom_size(custom, cx));
            let floats = matches!(window.window_bounds(), WindowBounds::Windowed(_));
            if floats && !window.is_fullscreen() {
                window.resize(sized(custom));
            }
        }
        self.fill_fields(window, cx);
    }

    /// The fields the custom size is typed in.
    fn custom_fields(&self, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let field = |input: &Entity<TextInput>| {
            div()
                .w(FIELD_WIDTH)
                .px_3()
                .py_1p5()
                .rounded_lg()
                .bg(rgb(theme.raised))
                .child(input.clone())
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .child(field(&self.width))
            .child(div().text_color(rgb(theme.muted)).child("×"))
            .child(field(&self.height))
            .child(
                Button::new("apply-custom-size")
                    .label(cx.tr("Apply"))
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(|settings, _, window, cx| {
                        settings.apply_custom(window, cx);
                    })),
            )
    }

    /// A way to open, checked when it is the one `chosen`.
    fn choice(startup: Startup, chosen: Startup, cx: &mut Context<Self>) -> Stateful<Div> {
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
            .on_click(cx.listener(move |settings, _, window, cx| {
                if startup == Startup::Custom {
                    settings.apply_custom(window, cx);
                } else {
                    settings
                        .layout
                        .update(cx, |layout, cx| layout.set_startup(startup, cx));
                }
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
        Startup::Custom => ("Custom size", "The width and height you type, every time."),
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
            .when(chosen == Startup::Custom, |page| {
                page.child(self.custom_fields(cx))
            })
    }
}
