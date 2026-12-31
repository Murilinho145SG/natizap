//! What the window shows beside the side column with no chat open: what
//! to do from the place the rail shows, and what is coming up.

use chrono::Local;
use gpui::prelude::*;
use gpui::{Action, AnyElement, Context, Div, Stateful, div, px, rgb, svg};
use natizap_calendar::Event;
use natizap_chats::{GO_TO_CHAT, NEW_CHAT, NewChat, SwitchChat};
use natizap_groups::{NEW_GROUP, NewGroup};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Icon, Shortcut, Tr as _, action_card, empty_state, section_title};

use super::{Place, Root};
use crate::keys::{PALETTE, ShowPalette};

/// How many of the calendar's events the home shows.
const COMING_UP: usize = 3;

impl Root {
    /// The empty pane for the place the rail shows.
    pub(super) fn home(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = *cx.theme();
        let (icon, title, detail) = about(self.place);
        let mut cards: Vec<AnyElement> = Vec::new();
        match self.place {
            Place::Chats => {
                cards.push(go_to_chat("By name or by number", theme, cx).into_any_element());
                cards.push(
                    runs(
                        "home-new-chat",
                        Icon::Edit,
                        ["New chat", "With a contact or any number"],
                        NEW_CHAT,
                        NewChat,
                        theme,
                        cx,
                    )
                    .into_any_element(),
                );
                cards.push(new_group(theme, cx).into_any_element());
                cards.push(
                    runs(
                        "home-palette",
                        Icon::List,
                        ["Command palette", "Every action, by its name"],
                        PALETTE,
                        ShowPalette,
                        theme,
                        cx,
                    )
                    .into_any_element(),
                );
            }
            Place::Status => cards.push(
                action_card(
                    "home-post-status",
                    Icon::Plus,
                    cx.tr("Add status"),
                    cx.tr("Your contacts see it for a day"),
                    None,
                    theme,
                )
                .on_click(cx.listener(|root, _, window, cx| root.compose_status(window, cx)))
                .into_any_element(),
            ),
            Place::Calls => {
                cards.push(go_to_chat("Call from the top of a chat", theme, cx).into_any_element());
            }
            Place::Communities => cards.push(new_group(theme, cx).into_any_element()),
            Place::Channels | Place::Calendar => {}
        }
        let mut below = Vec::new();
        if !cards.is_empty() {
            below.push(column().gap_2().children(cards).into_any_element());
        }
        if self.place == Place::Chats {
            below.extend(self.coming_up(theme, cx).map(IntoElement::into_any_element));
            below.push(encrypted(theme, cx).into_any_element());
        }
        empty_state(icon, cx.tr(title), cx.tr(detail), below, theme)
    }

    /// The calendar's next events, each opening the chat it is with; none
    /// with nothing planned.
    fn coming_up(&self, theme: Theme, cx: &mut Context<Self>) -> Option<Div> {
        let events: Vec<Event> = self
            .calendar
            .read(cx)
            .events()
            .iter()
            .take(COMING_UP)
            .cloned()
            .collect();
        if events.is_empty() {
            return None;
        }
        let rows: Vec<_> = events
            .into_iter()
            .map(|event| Self::coming_event(event, theme, cx))
            .collect();
        Some(
            column()
                .child(
                    section_title(Icon::Calendar, cx.tr("Coming up"), theme)
                        .px_3()
                        .pb_1(),
                )
                .children(rows),
        )
    }

    fn coming_event(event: Event, theme: Theme, cx: &mut Context<Self>) -> Stateful<Div> {
        let when = event.when.label(Local::now().date_naive(), cx);
        let chat = event.chat.or_else(|| event.people.first().cloned());
        div()
            .id(("home-event", event.id.unsigned_abs()))
            .px_3()
            .py_1p5()
            .flex()
            .items_center()
            .gap_4()
            .rounded(theme.corner(8.0))
            .text_size(px(13.5))
            .child(div().flex_1().min_w_0().truncate().child(event.title))
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .child(when),
            )
            .when_some(chat, |row, chat| {
                row.cursor_pointer()
                    .hover(|row| row.bg(theme.hover))
                    .on_click(cx.listener(move |root, _, _, cx| {
                        root.open_planned(&chat, cx);
                    }))
            })
    }
}

/// What heads `place`'s empty pane: its icon, what to pick, and more on it.
fn about(place: Place) -> (Icon, &'static str, &'static str) {
    match place {
        Place::Chats => (
            Icon::Chats,
            "Pick a chat to read it here",
            "Or start from one of these",
        ),
        Place::Status => (
            Icon::Status,
            "Pick someone's status to watch it",
            "Each one stays up for a day",
        ),
        Place::Calls => (
            Icon::Call,
            "Pick a call to open its chat",
            "The button beside each one calls back",
        ),
        Place::Communities => (
            Icon::Community,
            "Pick a group to open its chat",
            "The ones you are not in can be joined",
        ),
        Place::Channels => (
            Icon::Channel,
            "Pick a channel to read it here",
            "Paste a link in the list to follow another",
        ),
        Place::Calendar => (
            Icon::Calendar,
            "Pick an event to open its chat",
            "Write one in the list, with its day or time",
        ),
    }
}

/// A column of the home, as wide as its cards read well.
fn column() -> Div {
    div().w_full().max_w(px(400.0)).pt_2().flex().flex_col()
}

/// A card that runs `action`, which `shortcut` runs too; `texts` are its
/// title and what it says under it.
fn runs(
    id: &'static str,
    icon: Icon,
    texts: [&'static str; 2],
    shortcut: Shortcut,
    action: impl Action,
    theme: Theme,
    cx: &Context<Root>,
) -> Stateful<Div> {
    let [title, detail] = texts.map(|text| cx.tr(text));
    action_card(id, icon, title, detail, Some(shortcut), theme)
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

fn go_to_chat(detail: &'static str, theme: Theme, cx: &Context<Root>) -> Stateful<Div> {
    runs(
        "home-go-to-chat",
        Icon::Search,
        ["Go to a chat", detail],
        GO_TO_CHAT,
        SwitchChat,
        theme,
        cx,
    )
}

fn new_group(theme: Theme, cx: &Context<Root>) -> Stateful<Div> {
    runs(
        "home-new-group",
        Icon::Community,
        ["New group", "Pick who is in it"],
        NEW_GROUP,
        NewGroup,
        theme,
        cx,
    )
}

fn encrypted(theme: Theme, cx: &Context<Root>) -> Div {
    div()
        .pt_4()
        .flex()
        .items_center()
        .gap_1p5()
        .text_size(px(12.5))
        .text_color(rgb(theme.muted))
        .child(
            svg()
                .path(Icon::Lock.path())
                .size(px(13.0))
                .text_color(rgb(theme.muted)),
        )
        .child(cx.tr("End-to-end encrypted"))
}
