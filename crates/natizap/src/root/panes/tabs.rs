//! Each pane's tabs: the chats it holds, the one shown open in the
//! messages' log for that pane, the others waiting to be chosen. A chat
//! picked in the list takes the pane's passing tab; one written in, or
//! opened in a tab on purpose, keeps its tab.

use gpui::prelude::*;
use gpui::{ClickEvent, Context, Div, MouseButton, SharedString, div, px};
use natizap_chats::ChatRow;
use natizap_layout::{PaneId, Tabs};
use natizap_messages::OpenChat;
use natizap_protocol::ChatId;
use natizap_ui::theme::Theme;
use natizap_ui::{
    Button, ButtonSize, ButtonVariant, Icon, TAB_PICTURE, TabFace, Tooltip, Tr as _, avatar,
    count_label, tab, tab_row,
};

use super::tab_drag::DraggedTab;
use super::{open_chat, pane};
use crate::root::Root;

/// A chat held in a tab: tabs tell chats apart by their address alone, so
/// the same chat never takes two tabs.
#[derive(Debug, Clone)]
pub(in crate::root) struct TabChat(pub(in crate::root) OpenChat);

impl PartialEq for TabChat {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}

impl Root {
    /// `id`'s tabs, none until a chat opens in it.
    pub(in crate::root) fn tabs_mut(&mut self, id: PaneId) -> &mut Tabs<TabChat> {
        self.panes.tabs.entry(id).or_default()
    }

    /// Opens the tab `id` shows in the log, as the chat list knows the
    /// chat now; closes the log's chat when it shows none.
    pub(in crate::root) fn show_tab(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let shown = self
            .panes
            .tabs
            .get(&id)
            .and_then(Tabs::active)
            .map(|TabChat(chat)| self.fresh(chat, cx));
        self.messages.update(cx, |log, cx| match shown {
            Some(chat) => log.open(pane(id), chat, cx),
            None => log.close(pane(id), cx),
        });
    }

    /// `chat` as the list knows it now: its unread count and silence
    /// change while it waits in a tab.
    fn fresh(&self, chat: &OpenChat, cx: &Context<Self>) -> OpenChat {
        let list = self.chats.read(cx);
        list.rows()
            .iter()
            .chain(list.archived().iter())
            .find(|row| row.id == chat.id)
            .map_or_else(|| chat.clone(), open_chat)
    }

    /// Calls the chats held in tabs, in every space, and those on screen as
    /// the list does now: a group may be renamed, or named only after its
    /// first message.
    pub(in crate::root) fn retitle_tabs(&mut self, cx: &mut Context<Self>) {
        let titles = self.chats.read(cx).titles();
        let spaces = self.spaces.parked.iter_mut().flatten();
        for TabChat(chat) in spaces
            .chain([&mut self.panes])
            .flat_map(|panes| panes.tabs.values_mut())
            .flat_map(Tabs::items_mut)
        {
            if let Some(title) = titles.get(&chat.id) {
                chat.title = title.clone();
            }
        }
        self.messages.update(cx, |log, cx| log.retitle(&titles, cx));
    }

    /// Opens `row`'s chat in a new tab of the focused pane.
    pub(in crate::root) fn open_in_tab(&mut self, row: &ChatRow, cx: &mut Context<Self>) {
        self.profile = None;
        self.arrangement.drawer = false;
        self.history.visit(row.id.clone());
        let focused = self.panes.tree.focused();
        self.tabs_mut(focused).open(TabChat(open_chat(row)));
        self.show_tab(focused, cx);
        self.light_focused(cx);
        cx.notify();
    }

    /// Shows the tab at `index` of pane `id`, giving the pane the keyboard.
    pub(in crate::root) fn pick_tab(&mut self, id: PaneId, index: usize, cx: &mut Context<Self>) {
        self.focus_pane(id, cx);
        if self.tabs_mut(id).activate(index) {
            self.profile = None;
            self.show_tab(id, cx);
            self.light_focused(cx);
            cx.notify();
        }
    }

    /// Shows the tab `delta` places along in the focused pane.
    pub(in crate::root) fn step_tab(&mut self, delta: isize, cx: &mut Context<Self>) {
        let focused = self.panes.tree.focused();
        self.tabs_mut(focused).step(delta);
        self.show_tab(focused, cx);
        self.light_focused(cx);
        cx.notify();
    }

    /// Closes the tab at `index` of pane `id`. Its last tab gone, a pane
    /// goes too, its room going to its neighbours; alone, it is left
    /// showing none.
    pub(in crate::root) fn close_tab(&mut self, id: PaneId, index: usize, cx: &mut Context<Self>) {
        self.profile = None;
        let _ = self.tabs_mut(id).take(index);
        let emptied = self.panes.tabs.get(&id).is_none_or(Tabs::is_empty);
        self.show_tab(id, cx);
        if emptied && self.panes.tree.close(id) {
            self.panes.views.remove(&id);
            self.panes.tabs.remove(&id);
        }
        self.light_focused(cx);
        cx.notify();
    }

    /// Closes every tab holding a chat `matching`, in every pane, and the
    /// panes left with none.
    pub(in crate::root) fn close_chats(
        &mut self,
        matching: impl Fn(&OpenChat) -> bool,
        cx: &mut Context<Self>,
    ) {
        self.spaces.drop_chats(&matching);
        let holding: Vec<(PaneId, usize)> = self
            .panes
            .tabs
            .iter()
            .flat_map(|(id, tabs)| {
                tabs.items()
                    .iter()
                    .enumerate()
                    .filter(|(_, TabChat(chat))| matching(chat))
                    .map(|(index, _)| (*id, index))
            })
            .collect();
        // From the right, so the places of those left to close hold.
        for (id, index) in holding.into_iter().rev() {
            self.close_tab(id, index, cx);
        }
    }

    /// The row of `id`'s tabs over the pane, while the chat area is split:
    /// a lone pane's tabs sit in the title strip instead, as a browser's.
    pub(in crate::root) fn tab_bar(
        &self,
        id: PaneId,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if !self.panes.tree.is_split() {
            return None;
        }
        Some(
            div()
                .flex_none()
                .px_3()
                .pt(px(6.0))
                .child(self.tabs_of(id, theme, cx)?),
        )
    }

    /// The lone pane's tabs, for the title strip. A press on them is
    /// theirs: left to the strip, dragging a tab would move the window.
    pub(in crate::root) fn title_tabs(&self, theme: Theme, cx: &mut Context<Self>) -> Option<Div> {
        if self.panes.tree.is_split() {
            return None;
        }
        let tabs = self.tabs_of(self.panes.tree.focused(), theme, cx)?;
        Some(
            tabs.min_w_0()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()),
        )
    }

    /// `id`'s tabs, while it holds any, ending in a button opening
    /// another: a click shows a tab, a double click keeps a passing one,
    /// a middle click or its button closes it.
    fn tabs_of(&self, id: PaneId, theme: Theme, cx: &mut Context<Self>) -> Option<Div> {
        let tabs = self.panes.tabs.get(&id).filter(|tabs| !tabs.is_empty())?;
        let unread: Vec<u32> = {
            let list = self.chats.read(cx);
            tabs.items()
                .iter()
                .map(|TabChat(chat)| {
                    list.rows()
                        .iter()
                        .find(|row| row.id == chat.id)
                        .map_or(0, |row| row.unread)
                })
                .collect()
        };
        let pictures: Vec<_> = tabs
            .items()
            .iter()
            .map(|TabChat(chat)| {
                self.pictures
                    .update(cx, |pictures, cx| pictures.picture(&chat.id, cx))
            })
            .collect();
        let passing_note = cx.tr("Passing tab: send a message or double click to keep it");
        let mut row = tab_row(format!("tabs-{}", id.0));
        for (index, (TabChat(chat), picture)) in tabs.items().iter().zip(pictures).enumerate() {
            let active = index == tabs.active_index();
            let passing = tabs.passing_index() == Some(index);
            let count = unread[index];
            let face = TabFace {
                title: chat.title.clone(),
                badge: (!active && count > 0).then(|| count_label(count).into()),
                active,
                passing,
            };
            let picture = avatar(chat.id.as_str(), &chat.title, picture, px(TAB_PICTURE));
            let close = cx.listener(move |this, (), _, cx| this.close_tab(id, index, cx));
            let dragged = DraggedTab {
                from: id,
                index,
                title: chat.title.clone(),
            };
            let shown = tab(
                format!("tab-{}-{index}", id.0),
                face,
                Some(picture.into_any_element()),
                move |window, cx| close(&(), window, cx),
                theme,
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    this.tabs_mut(id).keep(index);
                    cx.notify();
                }
                this.pick_tab(id, index, cx);
            }))
            .on_drag(dragged, DraggedTab::chip)
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _, _, cx| this.close_tab(id, index, cx)),
            )
            .when(passing, |tab| tab.tooltip(Tooltip::text(passing_note)));
            row = row.child(shown);
        }
        let more = Button::new(SharedString::from(format!("tab-new-{}", id.0)))
            .icon(Icon::Plus)
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Small)
            .round()
            .tooltip(cx.tr("New tab (Ctrl+T)"))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.focus_pane(id, cx);
                this.open_switcher(true, window, cx);
            }));
        Some(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(row.min_w_0())
                .child(more),
        )
    }

    /// Keeps every tab holding `chat`, as a message sent there uses it.
    pub(in crate::root) fn keep_tabs_of(&mut self, chat: &ChatId, cx: &mut Context<Self>) {
        for tabs in self.panes.tabs.values_mut() {
            let held = tabs
                .items()
                .iter()
                .position(|TabChat(open)| open.id == *chat || open.addresses.contains(chat));
            if let Some(index) = held {
                tabs.keep(index);
            }
        }
        cx.notify();
    }
}
