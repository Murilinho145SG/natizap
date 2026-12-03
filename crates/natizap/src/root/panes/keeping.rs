//! The panes kept between runs: laid out again as the last run left them,
//! each opening its chat again once the chat list has loaded.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{Context, Entity, Window};
use natizap_layout::{Layout, PaneId};
use natizap_messages::Pane;
use natizap_spelling::Spelling;

use super::{Panes, TabChat, Wiring, open_chat, pane};
use crate::root::Root;

impl Root {
    /// The panes the last run left in `layout`, each with a conversation
    /// of its own, their chats opening again once the list loads; one
    /// pane when it left none.
    pub(in crate::root) fn kept_panes(
        layout: &Entity<Layout>,
        wiring: &Wiring,
        spelling: &Entity<Spelling>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Panes {
        cx.observe(&wiring.chats, |root, _, cx| root.open_kept_chats(cx))
            .detach();
        // A window opened again finds the list loaded, with nothing new
        // to tell.
        cx.defer_in(window, |root, _, cx| root.open_kept_chats(cx));
        let Some(kept) = layout.read(cx).panes().cloned() else {
            let first = Self::pane_view(Pane::FIRST, wiring, spelling.clone(), window, cx);
            return Panes::new(first);
        };
        let views: BTreeMap<_, _> = kept
            .tree
            .panes()
            .into_iter()
            .map(|id| {
                let view = Self::pane_view(pane(id), wiring, spelling.clone(), window, cx);
                (id, view)
            })
            .collect();
        Panes {
            keyboard_at: kept.tree.focused(),
            tree: kept.tree,
            views,
            tabs: BTreeMap::new(),
            area: Rc::default(),
            dragging: None,
            landing: None,
            waiting: kept.chats,
        }
    }

    /// Opens again the chats the panes showed last run, once the list
    /// holds them; chats gone or locked since are left closed.
    pub(in crate::root) fn open_kept_chats(&mut self, cx: &mut Context<Self>) {
        let list = self.chats.read(cx);
        if self.panes.waiting.is_empty() || list.rows().is_empty() {
            return;
        }
        let locked = list.locked_addresses();
        let found: Vec<_> = std::mem::take(&mut self.panes.waiting)
            .into_iter()
            .filter_map(|(id, chat)| {
                let row = list
                    .rows()
                    .iter()
                    .chain(list.archived().iter())
                    .find(|row| row.id.as_str() == chat && !locked.contains(&row.id))?;
                Some((id, open_chat(row)))
            })
            .collect();
        for (id, chat) in found {
            self.tabs_mut(id).replace_active(TabChat(chat));
            self.show_tab(id, cx);
        }
        self.light_focused(cx);
        cx.notify();
    }

    /// Keeps the panes and their chats as they are now, for the next run:
    /// not while a gap between them is dragged, nor before the chats of
    /// the last run are open again.
    pub(in crate::root) fn remember_panes(&self, cx: &mut Context<Self>) {
        if self.panes.dragging.is_some() || !self.panes.waiting.is_empty() {
            return;
        }
        let panes = self.panes.tree.panes();
        let chats: Vec<(PaneId, String)> = panes
            .iter()
            .filter_map(|id| {
                let open = self.messages.read(cx).open_chat(pane(*id))?;
                Some((*id, open.id.as_str().to_owned()))
            })
            .collect();
        let tree = self.panes.tree.clone();
        self.shared
            .layout
            .update(cx, |layout, cx| layout.keep_panes(&tree, chats, cx));
    }
}
