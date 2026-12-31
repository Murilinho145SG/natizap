//! The components window's sections, each a component in its states.

use crate::components::alert::{Alert, AlertTone};
use crate::components::badge::{BadgeTone, badge, count_label, verified_seal};
use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::code_block::code_block;
use crate::components::drag_chip::drag_chip_demo;
use crate::components::empty_state::empty_state;
use crate::components::keycaps::keycaps;
use crate::components::link_card::link_card_demo;
use crate::components::place::{action_card, day_title, list_empty, place_title, section_title};
use crate::components::progress::progress;
use crate::components::rail::{RAIL_AVATAR, Rail, rail_avatar};
use crate::components::resize::resize_demo;
use crate::components::shortcuts_sheet::shortcuts_sheet;
use crate::components::skeleton::skeleton;
use crate::components::tabs::tabs_demo;
use crate::hotkeys::{Hotkey, HotkeyGroup};
use crate::theme::{ActiveTheme as _, CornerStyle, Theme};
use crate::{Icon, Shortcut, avatar};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, FontWeight, NoAction, SharedString, Window, div, px, rgb,
};

pub(super) fn section(name: &'static str, body: impl IntoElement, theme: Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme.muted))
                .child(name),
        )
        .child(body)
}

pub(super) fn row() -> Div {
    div().flex().flex_wrap().items_center().gap_3()
}

pub(super) fn buttons() -> Div {
    let variants = [
        ("Primary", ButtonVariant::Primary),
        ("Secondary", ButtonVariant::Secondary),
        ("Ghost", ButtonVariant::Ghost),
        ("Danger", ButtonVariant::Danger),
    ];
    let sizes = [
        ("small", ButtonSize::Small),
        ("medium", ButtonSize::Medium),
        ("large", ButtonSize::Large),
    ];
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(row().children(variants.map(|(name, variant)| {
            Button::new(SharedString::from(format!("variant-{name}")))
                .label(name)
                .variant(variant)
        })))
        .child(row().children(sizes.map(|(name, size)| {
            Button::new(SharedString::from(format!("size-{name}")))
                .label(name)
                .icon(Icon::Send)
                .size(size)
        })))
        .child(row().children(sizes.map(|(name, size)| {
            Button::new(SharedString::from(format!("round-{name}")))
                .icon(Icon::Send)
                .size(size)
                .round()
                .tooltip(format!("Round, {name}"))
        })))
        .child(
            row()
                .child(
                    Button::new("ghost-off")
                        .icon(Icon::Emoji)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .tooltip("Ghost"),
                )
                .child(
                    Button::new("ghost-selected")
                        .icon(Icon::Emoji)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .selected(true)
                        .tooltip("Ghost, selected"),
                ),
        )
}

pub(super) fn badges(theme: Theme) -> Div {
    row()
        .child(badge("3", BadgeTone::Accent, theme))
        .child(badge(count_label(1500), BadgeTone::Accent, theme))
        .child(badge("12", BadgeTone::Muted, theme))
        .child(badge("", BadgeTone::Accent, theme))
        .child(verified_seal(18.0, theme))
}

/// A bubble, a card and a control in every corner style.
pub(super) fn corner_styles(theme: Theme) -> Div {
    row().children(CornerStyle::ALL.map(|corners| {
        let theme = Theme { corners, ..theme };
        theme
            .glass(div())
            .rounded(theme.corner(26.0))
            .bg(theme.glass_fill())
            .w(px(180.0))
            .p_4()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(corners.label())
            .child(
                theme
                    .glass_low(div())
                    .rounded(theme.corner(14.0))
                    .bg(rgb(theme.outgoing))
                    .px_3()
                    .py_2()
                    .child("On my way"),
            )
            .child(
                div()
                    .rounded(theme.capsule())
                    .bg(rgb(theme.accent))
                    .text_color(rgb(theme.accent_ink))
                    .px_4()
                    .py_1()
                    .child("Send"),
            )
            .child(badge("3", BadgeTone::Accent, theme))
    }))
}

pub(super) fn avatars() -> Div {
    row()
        .child(avatar("a", "Ana", None, px(28.0)))
        .child(avatar("b", "Bruno", None, px(40.0)))
        .child(avatar("c", "Carla", None, px(56.0)))
}

pub(super) fn rail_demo(theme: Theme) -> Div {
    div().h(px(260.0)).child(
        Rail::new()
            .top(
                Button::new("rail-chats")
                    .icon(Icon::Chats)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .selected(true)
                    .tooltip("Chats"),
            )
            .bottom(
                Button::new("rail-settings")
                    .icon(Icon::Settings)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip("Settings"),
            )
            .bottom(rail_avatar(
                "rail-me",
                avatar("me", "Dani", None, px(RAIL_AVATAR)),
                false,
                theme,
            )),
    )
}

pub(super) fn progress_bars(theme: Theme) -> Div {
    div()
        .w(px(320.0))
        .flex()
        .flex_col()
        .gap_4()
        .child(progress(0.0, theme))
        .child(progress(0.35, theme))
        .child(progress(1.0, theme))
}

pub(super) fn skeleton_row(theme: Theme) -> AnyElement {
    div()
        .w(px(320.0))
        .flex()
        .items_center()
        .gap_3()
        .child(skeleton(
            "avatar",
            div().size(px(48.0)).rounded_full(),
            theme,
        ))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap_2()
                .child(skeleton(
                    "title",
                    div().w(px(140.0)).h(px(12.0)).rounded(theme.corner(6.0)),
                    theme,
                ))
                .child(skeleton(
                    "preview",
                    div().w_full().h(px(10.0)).rounded(theme.corner(6.0)),
                    theme,
                )),
        )
        .into_any_element()
}

pub(super) fn alerts() -> Div {
    div()
        .w(px(420.0))
        .flex()
        .flex_col()
        .gap_3()
        .child(Alert::new(AlertTone::Info, "Linked").description("Your chats are syncing."))
        .child(
            Alert::new(AlertTone::Warning, "Reconnecting…")
                .description("The connection dropped. natizap keeps trying."),
        )
        .child(Alert::new(AlertTone::Error, "Not sent").description("Tap to try again."))
}

pub(super) fn code_sample(theme: Theme) -> Div {
    div().w(px(420.0)).child(code_block(
        "// Greets everyone in the chat\nfn greet(names: &[String]) -> usize {\n    for name in names {\n        println!(\"Hello, {name}!\");\n    }\n    names.len() * 2\n}", theme))
}

/// A settings page that only says what it is about.
pub(super) struct DemoPage(pub(super) &'static str);

impl Render for DemoPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_5()
            .py_3()
            .text_color(rgb(cx.theme().muted))
            .child(self.0)
    }
}

/// The shortcuts sheet with a few made-up shortcuts.
pub(super) fn shortcuts_sample(theme: Theme, cx: &App) -> Div {
    let groups = [
        HotkeyGroup::new(
            "Chats",
            vec![
                Hotkey::new(Shortcut::new("secondary-k"), "Go to a chat", NoAction),
                Hotkey::new(Shortcut::new("alt-down"), "Next chat", NoAction),
            ],
        ),
        HotkeyGroup::new(
            "Calls",
            vec![Hotkey::new(
                Shortcut::new("secondary-shift-m"),
                "Mute or unmute",
                NoAction,
            )],
        ),
    ];
    shortcuts_sheet(&groups, theme, cx)
}

/// Keycaps for a short and a long shortcut.
pub(super) fn keycaps_sample(theme: Theme) -> Div {
    row()
        .child(keycaps(Shortcut::new("secondary-k"), theme))
        .child(keycaps(Shortcut::new("alt-shift-down"), theme))
}

/// A place's title and headings, an action, and an empty list.
pub(super) fn place_sample(theme: Theme) -> Div {
    div()
        .w(px(380.0))
        .flex()
        .flex_col()
        .gap_3()
        .child(
            place_title("Chats").child(
                Button::new("place-new")
                    .icon(Icon::Edit)
                    .variant(ButtonVariant::Ghost)
                    .round(),
            ),
        )
        .child(section_title(Icon::Bell, "Ringtone", theme))
        .child(day_title("Yesterday", theme))
        .child(action_card(
            "place-action",
            Icon::Search,
            "Go to a chat",
            "By name or number",
            Some(Shortcut::new("secondary-k")),
            theme,
        ))
        .child(list_empty(
            Icon::Call,
            "No calls yet",
            "Calls you make or receive show up here.",
            theme,
        ))
        .child(empty_sample(theme))
}

/// An empty pane.
pub(super) fn empty_sample(theme: Theme) -> Div {
    div()
        .h(px(260.0))
        .rounded(theme.corner(12.0))
        .overflow_hidden()
        .child(empty_state(
            Icon::Chats,
            "Pick a chat to read it here",
            "Or start from the list",
            [],
            theme,
        ))
}

/// A few made-up shortcuts for the palette to search.
pub(super) fn sample_hotkeys() -> HotkeyGroup {
    HotkeyGroup::new(
        "Chats",
        vec![
            Hotkey::new(Shortcut::new("secondary-k"), "Go to a chat", NoAction),
            Hotkey::new(Shortcut::new("secondary-n"), "New chat", NoAction),
            Hotkey::new(Shortcut::new("alt-down"), "Next chat", NoAction),
        ],
    )
}

/// The components arranging the window's parts: resizing, dragging and
/// tabs.
pub(super) fn arranging(theme: Theme) -> [Div; 3] {
    [
        section("Resize handle", resize_demo(theme), theme),
        section("Drag chip", drag_chip_demo(theme), theme),
        section("Tabs", tabs_demo(theme), theme),
    ]
}

/// The keycaps and the link card.
pub(super) fn keycaps_and_link_card(theme: Theme) -> [Div; 2] {
    let card = link_card_demo().map(|card| card.draw("demo", theme));
    [
        section("Keycaps", keycaps_sample(theme), theme),
        section("Link card", row().children(card), theme),
    ]
}
