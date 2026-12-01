//! The Communities place, and the communities told which groups the
//! account is in.

use gpui::prelude::*;
use gpui::{Context, Entity};
use natizap_chats::ChatList;
use natizap_groups::{CommunitiesPane, CommunityBook, CommunityGroupOpened};

use super::{Place, Root};

impl Root {
    /// Keeps the communities told which group chats the account is in.
    pub(super) fn follow_communities(
        communities: &Entity<CommunityBook>,
        chats: &Entity<ChatList>,
        cx: &mut Context<Self>,
    ) {
        let book = communities.clone();
        cx.observe(chats, move |_, chats, cx| {
            let list = chats.read(cx);
            let groups = list
                .rows()
                .iter()
                .chain(list.archived().iter())
                .flat_map(|row| row.addresses.iter())
                .filter(|address| address.is_group())
                .cloned()
                .collect();
            book.update(cx, |book, cx| book.set_member_of(groups, cx));
        })
        .detach();
    }

    /// Shows the Communities place in place of the chat list.
    pub(super) fn show_communities_place(&mut self, cx: &mut Context<Self>) {
        if self.places.communities.is_none() {
            let book = self.communities.clone();
            let pane = cx.new(|cx| CommunitiesPane::new(book, cx));
            cx.subscribe(&pane, |root, _, opened: &CommunityGroupOpened, cx| {
                root.place = Place::Chats;
                root.chat_with(&opened.group, opened.name.clone(), cx);
            })
            .detach();
            self.places.communities = Some(pane);
        }
        self.own_shown = false;
        self.place = Place::Communities;
        cx.notify();
    }
}
