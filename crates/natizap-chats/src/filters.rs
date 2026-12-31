//! What narrows the chat list: the search field, the filter chips, and the
//! archived chats in place of the rest.

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Div, Entity, FontWeight, SharedString, Stateful, Window, div, px, rgb, svg,
};
use natizap_ui::theme::Theme;
use natizap_ui::{Button, ButtonSize, ButtonVariant, Icon, TextInput, Tr as _};

use crate::list::ChatRow;
use crate::lists::ListChip;

/// Which chats the list shows, as the chips above it choose.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Filter {
    #[default]
    All,
    Unread,
    /// The favorites the phone keeps.
    Favorites,
    Groups,
    /// One of the lists the phone keeps, by its id.
    List(SharedString),
}

impl Filter {
    const BUILT_IN: [Self; 4] = [Self::All, Self::Unread, Self::Favorites, Self::Groups];

    /// The built-in chip's name, in English.
    fn label(&self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Unread => "Unread",
            Self::Favorites => "Favorites",
            Self::Groups => "Groups",
            Self::List(_) => "List",
        }
    }

    /// What marks the chip; none on All, which narrows nothing.
    fn icon(&self) -> Option<Icon> {
        match self {
            Self::All => None,
            Self::Unread => Some(Icon::Unread),
            Self::Favorites => Some(Icon::Star),
            Self::Groups => Some(Icon::Community),
            Self::List(_) => Some(Icon::List),
        }
    }

    fn keeps(&self, row: &ChatRow) -> bool {
        match self {
            Self::All => true,
            Self::Unread => unread(row),
            Self::Favorites => row.favorite,
            Self::Groups => row.id.is_group(),
            Self::List(id) => row.lists.contains(id),
        }
    }
}

/// Whether `row` has something to read.
pub(crate) fn unread(row: &ChatRow) -> bool {
    row.unread > 0 || row.marked_unread
}

/// How many of `rows` have something to read, muted ones too.
pub(crate) fn count_unread(rows: &[ChatRow]) -> u32 {
    let waiting = rows.iter().filter(|row| unread(row)).count();
    u32::try_from(waiting).unwrap_or(u32::MAX)
}

/// The rows of `rows` that `filter` keeps and that answer `query`.
pub(crate) fn narrowed(rows: &[ChatRow], filter: &Filter, query: &str) -> Vec<ChatRow> {
    rows.iter()
        .filter(|row| filter.keeps(row) && row.matches(query))
        .cloned()
        .collect()
}

/// What the list says when the chip in use leaves no chat in it, rather
/// than showing nothing at all.
pub(crate) fn none_shown(filter: &Filter, theme: Theme, cx: &App) -> Div {
    div()
        .pt_10()
        .px_6()
        .flex()
        .justify_center()
        .text_size(px(13.5))
        .text_color(rgb(theme.muted))
        .child(cx.tr(match filter {
            Filter::All => "No chats here",
            Filter::Unread => "You're all caught up",
            Filter::Favorites => "No favorites: add them on your phone",
            Filter::Groups => "No groups",
            Filter::List(_) => "No chats in this list",
        }))
}

/// The rounded search field.
pub(crate) fn search_field(input: &Entity<TextInput>, theme: Theme) -> Div {
    div()
        .mx_3()
        .px_3()
        .h(px(36.0))
        .flex()
        .items_center()
        .gap_2()
        .rounded(theme.capsule())
        .bg(rgb(theme.raised))
        .text_size(px(14.0))
        .child(
            svg()
                .path(Icon::Search.path())
                .size(px(15.0))
                .flex_none()
                .text_color(rgb(theme.muted)),
        )
        .child(div().flex_1().min_w_0().child(input.clone()))
}

/// The filter chips, `chosen` lit: the built-in ones, then the phone's
/// lists, each with how many of its chats have something to read, and one
/// making a new list.
pub(crate) fn chips(
    chosen: &Filter,
    rows: &[ChatRow],
    lists: &[ListChip],
    on_choose: impl Fn(Filter, &mut App) + Clone + 'static,
    on_new: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    theme: Theme,
    cx: &App,
) -> Stateful<Div> {
    let counted = |filter: &Filter, name: &str| -> SharedString {
        let count = match filter {
            Filter::Unread | Filter::List(_) => rows
                .iter()
                .filter(|row| unread(row) && filter.keeps(row))
                .count(),
            _ => 0,
        };
        if count > 0 {
            format!("{name} {count}").into()
        } else {
            SharedString::from(name.to_owned())
        }
    };
    let built_in = Filter::BUILT_IN.map(|filter| {
        let label = counted(&filter, cx.tr(filter.label()));
        (filter, label)
    });
    let lists = lists.iter().map(|list| {
        let filter = Filter::List(list.id.clone());
        let label = counted(&filter, &list.name);
        (filter, label)
    });
    // Scrolls sideways once the column is too narrow for every chip.
    div()
        .id("filter-chips")
        .px_3()
        .flex()
        .gap_1p5()
        .overflow_x_scroll()
        .children(
            built_in
                .into_iter()
                .chain(lists)
                .enumerate()
                .map(|(index, (filter, label))| {
                    let on = filter == *chosen;
                    let on_choose = on_choose.clone();
                    chip(index, filter.icon(), label, on, theme)
                        .on_click(move |_, _, cx| on_choose(filter.clone(), cx))
                }),
        )
        .child(
            Button::new("new-list-chip")
                .icon(Icon::Plus)
                .size(ButtonSize::Small)
                .variant(ButtonVariant::Ghost)
                .round()
                .tooltip(cx.tr("New list"))
                .on_click(on_new),
        )
}

/// One filter chip, filled in the accent while `on`.
fn chip(
    index: usize,
    icon: Option<Icon>,
    label: SharedString,
    on: bool,
    theme: Theme,
) -> Stateful<Div> {
    div()
        .id(("filter-chip", index))
        .flex_none()
        .px_2p5()
        .h(px(28.0))
        .flex()
        .items_center()
        .gap_1()
        .rounded(theme.capsule())
        .border_1()
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .map(|chip| {
            if on {
                chip.bg(rgb(theme.accent))
                    .border_color(rgb(theme.accent))
                    .text_color(rgb(theme.accent_ink))
            } else {
                chip.border_color(rgb(theme.line))
                    .text_color(rgb(theme.muted))
                    .hover(|chip| chip.text_color(rgb(theme.text)))
            }
        })
        .children(icon.map(|icon| {
            svg()
                .path(icon.path())
                .size(px(14.0))
                .flex_none()
                .text_color(rgb(if on { theme.accent_ink } else { theme.muted }))
        }))
        .child(label)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use natizap_protocol::ChatId;

    use super::*;

    fn row(id: &str, title: &str, unread: u32) -> ChatRow {
        ChatRow {
            id: ChatId::new(id),
            addresses: Arc::from([ChatId::new(id)]),
            title: title.to_owned().into(),
            preview: None,
            said: None,
            preview_kind: None,
            looked_up: false,
            nameless: false,
            sent_at: None,
            unread,
            marked_unread: false,
            pinned: false,
            favorite: false,
            muted: false,
            verified: false,
            business: false,
            disappearing: None,
            lists: Arc::default(),
        }
    }

    #[test]
    fn narrows_by_chip_name_and_number() {
        let mut padaria = row("5541988776655@s.whatsapp.net", "Padaria", 1);
        padaria.lists = Arc::from([SharedString::from("7")]);
        let rows = [
            row("5511987654321@s.whatsapp.net", "Bruno", 0),
            row("120363@g.us", "Família", 2),
            padaria,
        ];
        let titles = |filter, query| -> Vec<String> {
            narrowed(&rows, &filter, query)
                .iter()
                .map(|row| row.title.to_string())
                .collect()
        };
        assert_eq!(titles(Filter::Unread, ""), ["Família", "Padaria"]);
        assert_eq!(titles(Filter::Groups, ""), ["Família"]);
        assert_eq!(titles(Filter::All, "FAMÍ"), ["Família"]);
        assert_eq!(titles(Filter::All, "11 98765"), ["Bruno"]);
        assert_eq!(titles(Filter::Unread, "bruno"), Vec::<String>::new());
        assert_eq!(titles(Filter::List("7".into()), ""), ["Padaria"]);
        assert_eq!(titles(Filter::List("8".into()), ""), Vec::<String>::new());
    }

    #[test]
    fn counts_the_chats_with_something_to_read_not_their_messages() {
        let mut marked = row("3@lid", "Carla", 0);
        marked.marked_unread = true;
        let mut muted = row("4@lid", "Davi", 1);
        muted.muted = true;
        let rows = [
            row("1@lid", "Ana", 0),
            row("2@lid", "Bruno", 5),
            marked,
            muted,
        ];
        assert_eq!(count_unread(&rows), 3);
        assert_eq!(count_unread(&rows[..1]), 0);
    }
}
