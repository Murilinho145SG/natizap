//! Going to any chat by typing part of its name, from anywhere: the quick
//! switcher Ctrl+K opens.

use gpui::prelude::*;
use gpui::{
    Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent,
    ScrollStrategy, SharedString, UniformListScrollHandle, Window, actions, div, px, rgb,
    uniform_list,
};
use natizap_profiles::ProfilePictures;
use natizap_ui::text_input::{Down, Submit, Up};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{BadgeTone, TextInput, avatar, badge, count_label, dialog};

use crate::list::{ChatList, ChatRow};
use crate::picker::PickerDismissed;
use crate::view::ChatSelected;

actions!(
    chats,
    [
        /// Opens the quick switcher, to go to a chat by name.
        SwitchChat
    ]
);

const ROW_HEIGHT: f32 = 52.0;

/// A search field over every chat, archived ones too, best match first:
/// the arrows move through the matches, Enter opens one. Emits
/// [`ChatSelected`] or [`PickerDismissed`].
#[derive(Debug)]
pub struct ChatSwitcher {
    list: Entity<ChatList>,
    pictures: Entity<ProfilePictures>,
    search: Entity<TextInput>,
    /// The match Enter opens.
    lit: usize,
    scroll: UniformListScrollHandle,
}

impl EventEmitter<ChatSelected> for ChatSwitcher {}
impl EventEmitter<PickerDismissed> for ChatSwitcher {}

impl Focusable for ChatSwitcher {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl ChatSwitcher {
    /// A switcher over `list`'s chats, taking the keyboard.
    pub fn new(
        list: Entity<ChatList>,
        pictures: Entity<ProfilePictures>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| TextInput::new("Go to chat", cx));
        // Typing narrows the matches and lights the best one again.
        cx.observe(&search, |this, _, cx| {
            this.lit = 0;
            this.scroll.scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
        })
        .detach();
        cx.observe(&pictures, |_, _, cx| cx.notify()).detach();
        window.focus(&search.focus_handle(cx), cx);
        Self {
            list,
            pictures,
            search,
            lit: 0,
            scroll: UniformListScrollHandle::new(),
        }
    }

    fn matches(&self, cx: &gpui::App) -> Vec<ChatRow> {
        let list = self.list.read(cx);
        ranked(
            list.rows().iter().chain(list.archived().iter()),
            self.search.read(cx).text(),
        )
    }

    fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let count = self.matches(cx).len();
        if count == 0 {
            return;
        }
        self.lit = match down {
            true if self.lit + 1 < count => self.lit + 1,
            true => 0,
            false => self.lit.checked_sub(1).unwrap_or(count - 1),
        };
        self.scroll
            .scroll_to_item(self.lit, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn open(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.matches(cx).into_iter().nth(index) {
            cx.emit(ChatSelected(row));
        }
    }
}

/// The chats in `rows` matching `query`, those whose name starts with it
/// first, each part in the list's order.
fn ranked<'a>(rows: impl Iterator<Item = &'a ChatRow>, query: &str) -> Vec<ChatRow> {
    let query = query.trim().to_lowercase();
    let (mut starting, rest): (Vec<ChatRow>, Vec<ChatRow>) = rows
        .filter(|row| row.matches(&query))
        .cloned()
        .partition(|row| !query.is_empty() && row.title.to_lowercase().starts_with(&query));
    starting.extend(rest);
    starting
}

impl Render for ChatSwitcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let rows = self.matches(cx);
        let count = rows.len();
        let current = self.lit.min(count.saturating_sub(1));
        let list = uniform_list(
            "switcher-chats",
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|index| {
                        let row = &rows[index];
                        let picture = this
                            .pictures
                            .update(cx, |pictures, cx| pictures.picture(&row.id, cx));
                        let unread = row.unread > 0 || row.marked_unread;
                        div()
                            .id(SharedString::from(format!("switch-{}", row.id.as_str())))
                            .h(px(ROW_HEIGHT))
                            .px_3()
                            .flex()
                            .items_center()
                            .gap_3()
                            .rounded_lg()
                            .cursor_pointer()
                            .when(index == current, |row| row.bg(rgb(theme.raised)))
                            .hover(|row| row.bg(rgb(theme.hover)))
                            .on_click(cx.listener(move |this, _, _, cx| this.open(index, cx)))
                            .child(avatar(row.id.as_str(), &row.title, picture, px(36.0)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(rgb(theme.text))
                                    .when(unread, |title| title.font_weight(FontWeight::SEMIBOLD))
                                    .child(row.title.clone()),
                            )
                            .when(row.unread > 0, |line| {
                                line.child(badge(count_label(row.unread), BadgeTone::Accent, theme))
                            })
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.scroll)
        .flex_1()
        .min_h_0();

        let panel = div()
            .id("chat-switcher")
            .w(px(480.0))
            .h(px(420.0))
            .flex()
            .flex_col()
            .rounded_xl()
            .bg(rgb(theme.panel))
            .map(|surface| theme.glass(surface))
            .occlude()
            .capture_action(cx.listener(|this, _: &Up, _, cx| this.step(false, cx)))
            .capture_action(cx.listener(|this, _: &Down, _, cx| this.step(true, cx)))
            .capture_action(cx.listener(move |this, _: &Submit, _, cx| this.open(current, cx)))
            .capture_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    cx.emit(PickerDismissed);
                }
            }))
            .child(
                div()
                    .m_3()
                    .px_4()
                    .py_2p5()
                    .rounded_full()
                    .bg(rgb(theme.raised))
                    .text_color(rgb(theme.text))
                    .child(self.search.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .px_2()
                    .pb_2()
                    .child(list),
            );
        let switcher = cx.weak_entity();
        dialog(
            window,
            panel,
            move |_, cx| {
                let _ = switcher.update(cx, |_, cx| cx.emit(PickerDismissed));
            },
            theme,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use natizap_protocol::ChatId;

    use super::*;

    fn row(title: &str) -> ChatRow {
        ChatRow {
            id: ChatId::new(&format!("{title}@g.us")),
            addresses: Arc::from([ChatId::new(&format!("{title}@g.us"))]),
            title: title.to_owned().into(),
            preview: None,
            preview_kind: None,
            looked_up: false,
            sent_at: None,
            unread: 0,
            marked_unread: false,
            pinned: false,
            muted: false,
            verified: false,
            business: false,
            disappearing: None,
        }
    }

    fn titles(rows: &[ChatRow], query: &str) -> Vec<String> {
        ranked(rows.iter(), query)
            .iter()
            .map(|row| row.title.to_string())
            .collect()
    }

    #[test]
    fn names_starting_with_the_query_come_first() {
        let rows = [row("Família Silva"), row("Ana"), row("Silvana")];
        assert_eq!(titles(&rows, "silva"), ["Silvana", "Família Silva"]);
    }

    #[test]
    fn with_nothing_typed_keeps_the_list_order() {
        let rows = [row("Bruno"), row("Ana")];
        assert_eq!(titles(&rows, ""), ["Bruno", "Ana"]);
    }
}
