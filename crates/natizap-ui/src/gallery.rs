//! Every component in every state, in a window of its own: where the look
//! is reviewed, and where a component lives until a feature uses it.

use crate::components::alert_dialog::AlertDialog;
use crate::components::button::{Button, ButtonVariant};
use crate::components::color_picker::ColorPicker;
use crate::components::command_palette::CommandPalette;
use crate::components::date_time_picker::{DateTimePicker, date_time_picker_demo};
use crate::components::emoji_picker::{EMOJI_PICKER_HEIGHT, EMOJI_PICKER_WIDTH, EmojiPicker};
use crate::components::menu::Menu;
use crate::components::scrollbar::scrollbar;
use crate::components::separator::separator;
use crate::components::settings_window::{SettingsClosed, SettingsPage, SettingsWindow};
use crate::components::slider::Slider;
use crate::components::swatches::swatches;
use crate::components::switch::Switch;
use crate::hotkeys::HotkeyGroup;
use crate::theme::{ActiveTheme as _, DISPLAY_FONT, Theme, base_font};
use crate::{Icon, window_frame};
use gpui::prelude::*;
use gpui::{App, Context, Div, Entity, FontWeight, ScrollHandle, Window, div, px, rgb};
use std::rc::Rc;

mod samples;

use samples::{
    DemoPage, alerts, arranging, avatars, badges, buttons, code_sample, corner_styles,
    keycaps_and_link_card, place_sample, progress_bars, rail_demo, row, sample_hotkeys, section,
    shortcuts_sample, skeleton_row,
};

/// The components window's content.
#[derive(Debug, Default)]
pub struct Gallery {
    dialog_open: bool,
    /// The settings window shown, while it is.
    settings: Option<Entity<SettingsWindow>>,
    /// The colour picker on show, made at the first draw.
    picker: Option<Entity<ColorPicker>>,
    /// The command palette on show, made at the first draw.
    palette: Option<Entity<CommandPalette>>,
    /// The date and time picker on show, made at the first draw.
    date_picker: Option<Entity<DateTimePicker>>,
    /// The emoji picker on show, made at the first draw.
    emoji: Option<Entity<EmojiPicker>>,
    switch_on: bool,
    /// Where the demo slider stands.
    slider_value: f32,
    /// Which of the demo swatches is chosen.
    swatch: usize,
    scroll: ScrollHandle,
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let picker = self
            .picker
            .get_or_insert_with(|| cx.new(|_| ColorPicker::new(theme.accent, false)))
            .clone();
        let palette = self.palette(window, cx);
        let title = div()
            .font_family(DISPLAY_FONT)
            .font_weight(FontWeight::BOLD)
            .text_size(px(17.0))
            .child("Components");
        let sections = div()
            .id("gallery")
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(theme.pane))
            .p_8()
            .flex()
            .flex_col()
            .gap_10()
            .child(section("Button", buttons(), theme))
            .child(section("Badge", badges(theme), theme))
            .child(section(
                "Tooltip",
                row().child(
                    Button::new("tooltip-demo")
                        .icon(Icon::Reply)
                        .variant(ButtonVariant::Secondary)
                        .round()
                        .tooltip("Reply"),
                ),
                theme,
            ))
            .child(section("Corners", corner_styles(theme), theme))
            .child(section("Switch", self.switches(cx), theme))
            .child(section("Slider", self.sliders(cx), theme))
            .child(section("Swatches", self.swatches(cx), theme))
            .child(section("Code block", code_sample(theme), theme))
            .child(section("Avatar", avatars(), theme))
            .child(section("Rail", rail_demo(theme), theme))
            .children(arranging(theme))
            .child(section(
                "Separator",
                div().w(px(320.0)).child(separator(theme)),
                theme,
            ))
            .child(section("Skeleton", skeleton_row(theme), theme))
            .child(section("Progress", progress_bars(theme), theme))
            .child(section("Scrollbar", self.scrolled(window, cx), theme))
            .child(section("Alert", alerts(), theme))
            .child(section(
                "Menu",
                Menu::new()
                    .action(Icon::Reply, "Reply", |_, _| {})
                    .action(Icon::Copy, "Copy", |_, _| {})
                    .separator()
                    .danger(Icon::Trash, "Delete", |_, _| {}),
                theme,
            ))
            .child(section("Dialogs", Self::dialog_buttons(cx), theme))
            .child(section("Color picker", row().child(picker), theme))
            .child(self.emoji_picker(theme, cx))
            .child(self.date_picker(theme, cx))
            .child(section(
                "Shortcuts sheet",
                shortcuts_sample(theme, cx),
                theme,
            ))
            .children(keycaps_and_link_card(theme))
            .child(section("Command palette", row().child(palette), theme))
            .child(section("Places", place_sample(theme), theme))
            .children(self.settings.clone())
            .when(self.dialog_open, |sections| {
                let gallery = cx.weak_entity();
                let close = move |_: &mut Window, cx: &mut App| {
                    let _ = gallery.update(cx, |gallery, cx| {
                        gallery.dialog_open = false;
                        cx.notify();
                    });
                };
                sections.child(
                    AlertDialog::new("Delete message?", close.clone())
                        .description("It is deleted for everyone in this chat.")
                        .action("Cancel", ButtonVariant::Ghost, close.clone())
                        .action("Delete", ButtonVariant::Danger, close),
                )
            });
        div()
            .size_full()
            .font(base_font())
            .text_color(rgb(theme.text))
            .child(window_frame(window, cx, title, sections, theme))
    }
}

impl Gallery {
    /// The emoji picker's section, the picker made at the first draw.
    fn emoji_picker(&mut self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let picker = self
            .emoji
            .get_or_insert_with(|| cx.new(|_| EmojiPicker::new()))
            .clone();
        let body = div()
            .w(px(EMOJI_PICKER_WIDTH))
            .h(px(EMOJI_PICKER_HEIGHT))
            .child(picker);
        section("Emoji picker", body, theme)
    }

    /// The date and time picker's section, the picker made at the first draw.
    fn date_picker(&mut self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let picker = self
            .date_picker
            .get_or_insert_with(|| date_time_picker_demo(cx))
            .clone();
        section("Date and time picker", row().child(picker), theme)
    }

    /// The command palette on show, made at the first draw.
    fn palette(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<CommandPalette> {
        if let Some(palette) = &self.palette {
            return palette.clone();
        }
        let groups: Rc<[HotkeyGroup]> = Rc::from(vec![sample_hotkeys()]);
        let palette = cx.new(|cx| CommandPalette::new(groups, window, cx));
        self.palette = Some(palette.clone());
        palette
    }

    /// Buttons that open an alert dialog and a settings window.
    fn dialog_buttons(cx: &mut Context<Self>) -> Div {
        row()
            .child(
                Button::new("open-dialog")
                    .label("Delete message")
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dialog_open = true;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("open-settings")
                    .label("Open settings")
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(|this, _, _, cx| this.open_settings(cx))),
            )
    }

    /// A settings window of two pages that say which they are.
    fn open_settings(&mut self, cx: &mut Context<Self>) {
        let pages = vec![
            SettingsPage::new(
                Icon::Palette,
                "Appearance",
                cx.new(|_| DemoPage("How natizap looks")),
            ),
            SettingsPage::new(
                Icon::Bell,
                "Notifications",
                cx.new(|_| DemoPage("How natizap tells you")),
            ),
        ];
        let settings = cx.new(|_| {
            SettingsWindow::new(pages)
                .action(Icon::Star, "What's new", "natizap", gpui::NoAction)
                .link(Icon::Discord, "Community", "Discord", "https://discord.com")
        });
        cx.subscribe(&settings, |this, _, _: &SettingsClosed, cx| {
            this.settings = None;
            cx.notify();
        })
        .detach();
        self.settings = Some(settings);
        cx.notify();
    }

    /// A switch that flips, beside one on and one off.
    fn switches(&self, cx: &mut Context<Self>) -> Div {
        row()
            .child(Switch::new("switch-demo", self.switch_on).on_toggle({
                let gallery = cx.weak_entity();
                move |on, _, cx| {
                    let _ = gallery.update(cx, |gallery, cx| {
                        gallery.switch_on = on;
                        cx.notify();
                    });
                }
            }))
            .child(Switch::new("switch-on", true))
            .child(Switch::new("switch-off", false))
    }

    /// Colors to choose one of.
    fn swatches(&self, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let colors = [theme.accent, theme.mint, theme.alert, theme.link];
        let gallery = cx.weak_entity();
        row().child(swatches(
            "swatch-demo",
            &colors,
            self.swatch,
            theme,
            move |index, _, cx| {
                let _ = gallery.update(cx, |gallery, cx| {
                    gallery.swatch = index;
                    cx.notify();
                });
            },
        ))
    }

    /// A slider that moves, with a mark where nothing changes.
    fn sliders(&self, cx: &mut Context<Self>) -> Div {
        row().child(
            div().w(px(240.0)).child(
                Slider::new("slider-demo", self.slider_value)
                    .mark(0.5)
                    .on_change({
                        let gallery = cx.weak_entity();
                        move |value, _, cx| {
                            let _ = gallery.update(cx, |gallery, cx| {
                                gallery.slider_value = value;
                                cx.notify();
                            });
                        }
                    }),
            ),
        )
    }

    /// A short list scrolled inside a box, with its scrollbar.
    fn scrolled(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        div()
            .relative()
            .w(px(320.0))
            .h(px(160.0))
            .rounded(theme.corner(8.0))
            .bg(rgb(theme.panel))
            .child(
                div()
                    .id("scrollbar-demo")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children((1..=16).map(|n| div().child(format!("Row {n}")))),
            )
            .child(scrollbar("scrollbar-demo-bar", &self.scroll, window, cx))
    }
}
