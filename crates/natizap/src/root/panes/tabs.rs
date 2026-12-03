//! Each pane's tabs: the chats it holds, the one shown open in the
//! messages' log for that pane, the others waiting to be chosen.

use gpui::prelude::*;
use gpui::{Context, Div, MouseButton, div, px};
use natizap_chats::ChatRow;
use natizap_layout::{PaneId, Tabs};
use natizap_messages::OpenChat;
use natizap_ui::theme::Theme;
use natizap_ui::{TabFace, count_label, tab, tab_row};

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

    /// The row of `id`'s tabs, while it holds more than one: a click shows
    /// a tab, a middle click or its button closes it.
    pub(in crate::root) fn tab_bar(
        &self,
        id: PaneId,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let tabs = self
            .panes
            .tabs
            .get(&id)
            .filter(|tabs| tabs.items().len() > 1)?;
        let list = self.chats.read(cx);
        let unread = |chat: &OpenChat| {
            list.rows()
                .iter()
                .find(|row| row.id == chat.id)
                .map_or(0, |row| row.unread)
        };
        let row = tabs.items().iter().enumerate().fold(
            tab_row(format!("tabs-{}", id.0)),
            |row, (index, TabChat(chat))| {
                let active = index == tabs.active_index();
                let count = unread(chat);
                let face = TabFace {
                    title: chat.title.clone(),
                    badge: (!active && count > 0).then(|| count_label(count).into()),
                    active,
                };
                let close = cx.listener(move |this, (), _, cx| this.close_tab(id, index, cx));
                let dragged = DraggedTab {
                    from: id,
                    index,
                    title: chat.title.clone(),
                };
                row.child(
                    tab(
                        format!("tab-{}-{index}", id.0),
                        face,
                        move |window, cx| close(&(), window, cx),
                        theme,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_tab(id, index, cx)))
                    .on_drag(dragged, DraggedTab::chip)
                    .on_mouse_up(
                        MouseButton::Middle,
                        cx.listener(move |this, _, _, cx| this.close_tab(id, index, cx)),
                    ),
                )
            },
        );
        Some(div().flex_none().px_3().pt(px(6.0)).child(row))
    }
}
