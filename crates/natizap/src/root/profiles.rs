//! Profiles beside the conversation, and the chats they lead to.

use std::collections::HashSet;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{Context, Entity, SharedString, Window};
use natizap_contacts::{
    ChatSettings, ChatSummary, ChatWanted, DisappearingChosen, MediaRequested, MuteToggled,
    OwnTagSet, PersonOpened, ProfileClosed, ProfilePanel, StarredRequested, Tile, TileOpened,
};
use natizap_messages::{ConversationView, MessageLog, OpenChat, ProfileRequested};
use natizap_protocol::ChatId;

use super::Root;

impl Root {
    /// Shows a profile beside the conversation when the conversation asks:
    /// the chat's from its header, or a group member's from their message.
    pub(super) fn open_profiles(
        conversation: &Entity<ConversationView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe_in(
            conversation,
            window,
            |root, _, request: &ProfileRequested, window, cx| {
                let request = request.clone();
                root.show_profile(
                    &request.chat,
                    &request.seen_as,
                    request.title,
                    request.verified,
                    window,
                    cx,
                );
            },
        )
        .detach();
    }

    /// Shows `chat`'s profile beside the conversation, named `title` until
    /// it loads.
    pub(super) fn show_profile(
        &mut self,
        chat: &ChatId,
        seen_as: &ChatId,
        title: SharedString,
        verified: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (protocol, pictures) = (self.protocol.clone(), self.pictures.clone());
        let panel = cx.new(|cx| {
            ProfilePanel::new(
                &protocol,
                &pictures,
                chat.clone(),
                seen_as.clone(),
                title.clone(),
                verified,
                cx,
            )
        });
        cx.subscribe(&panel, |root, _, _: &ProfileClosed, cx| {
            root.profile = None;
            cx.notify();
        })
        .detach();
        cx.subscribe_in(
            &panel,
            window,
            |root, _, opened: &PersonOpened, window, cx| {
                let opened = opened.clone();
                root.show_profile(
                    &opened.chat,
                    &opened.seen_as,
                    opened.title,
                    false,
                    window,
                    cx,
                );
            },
        )
        .detach();
        Self::add_members_through_picker(&panel, window, cx);
        cx.subscribe(&panel, |root, _, wanted: &ChatWanted, cx| {
            root.chat_with(&wanted.chat, wanted.title.clone(), cx);
        })
        .detach();
        let names = Arc::clone(self.chats.read(cx).names());
        // A person is a member under one address and has a chat under
        // another; a locked group stays out of sight here too.
        let list = self.chats.read(cx);
        let addresses = list.addresses_of(&HashSet::from([chat.clone(), seen_as.clone()]));
        let hidden = list.locked_addresses();
        let groups = self.groups_in_common.clone();
        panel.update(cx, |panel, cx| {
            panel.set_names(names, cx);
            panel.list_groups_in_common(&groups, addresses, hidden, cx);
        });
        self.share_tags(&panel, chat, cx);
        self.fill_profile(&panel, chat, title, cx);
        self.profile = Some(panel);
        self.show_upcoming(cx);
        cx.notify();
    }

    /// Shows a group's members with the tags the messages told of, as they
    /// change, and keeps the one set from its profile.
    fn share_tags(&self, panel: &Entity<ProfilePanel>, chat: &ChatId, cx: &mut Context<Self>) {
        if !chat.is_group() {
            return;
        }
        let (messages, group) = (self.messages.clone(), chat.clone());
        cx.subscribe(panel, move |_, _, OwnTagSet(tag), cx| {
            messages
                .read(cx)
                .own_tag_set(group.clone(), tag.clone(), cx);
        })
        .detach();
        let (messages, chat) = (self.messages.clone(), chat.clone());
        panel.update(cx, |_, cx| {
            show_tags(&messages, &chat, cx);
            cx.observe(&messages, move |_, messages, cx| {
                show_tags(&messages, &chat, cx);
            })
            .detach();
        });
    }

    /// Opens the chat with `address`, even one not in the list yet, named
    /// `title` until it has messages.
    pub(super) fn chat_with(
        &mut self,
        address: &ChatId,
        title: SharedString,
        cx: &mut Context<Self>,
    ) {
        let row = self
            .chats
            .read(cx)
            .rows()
            .iter()
            .chain(self.chats.read(cx).archived().iter())
            .find(|row| row.addresses.contains(address))
            .cloned();
        self.history.visit(address.clone());
        if let Some(row) = row {
            self.open_chat(&row, cx);
        } else {
            self.profile = None;
            let chat = OpenChat {
                id: address.clone(),
                verified: false,
                addresses: vec![address.clone()],
                title,
                unread: 0,
                muted: false,
            };
            let pane = self.focused_pane();
            self.messages
                .update(cx, |messages, cx| messages.open(pane, chat, cx));
            self.light(Some(address), cx);
        }
        cx.notify();
    }

    /// Gives the profile of `chat` what the other features know of it: its
    /// media and starred messages, which open in the conversation, and its
    /// notifications and disappearing messages, which it can change.
    fn fill_profile(
        &self,
        panel: &Entity<ProfilePanel>,
        chat: &ChatId,
        title: SharedString,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self
            .chats
            .read(cx)
            .rows()
            .iter()
            .find(|row| row.addresses.contains(chat))
            .cloned()
        else {
            return;
        };
        let settings = ChatSettings {
            muted: row.muted,
            disappearing: row.disappearing,
        };
        panel.update(cx, |panel, cx| panel.set_settings(settings, cx));

        let (addresses, shown) = (row.addresses.to_vec(), title.clone());
        cx.subscribe(panel, move |root, _, _: &MediaRequested, cx| {
            let (addresses, title) = (addresses.clone(), shown.clone());
            root.focused_view().update(cx, |conversation, cx| {
                conversation.browse_media(addresses, title, cx);
            });
        })
        .detach();
        let addresses = row.addresses.to_vec();
        cx.subscribe(panel, move |root, _, _: &StarredRequested, cx| {
            let (addresses, title) = (addresses.clone(), title.clone());
            root.focused_view().update(cx, |conversation, cx| {
                conversation.browse_starred(addresses, title, cx);
            });
        })
        .detach();

        let reading = self.messages.read(cx).overview(row.addresses.to_vec(), cx);
        let summarized = panel.clone();
        cx.spawn(async move |this, cx| {
            let overview = reading.await;
            let summary = ChatSummary {
                media: overview.media,
                tiles: overview
                    .recent
                    .iter()
                    .map(|tile| Tile {
                        image: tile.image.clone().map(Into::into),
                        length: tile.length.clone(),
                    })
                    .collect(),
                starred: overview.starred,
            };
            summarized.update(cx, |panel, cx| panel.set_summary(summary, cx));
            let tiles = overview.recent;
            let _ = this.update(cx, |_, cx| {
                cx.subscribe(&summarized, move |root, _, TileOpened(index), cx| {
                    if let Some(tile) = tiles.get(*index) {
                        root.focused_view()
                            .update(cx, |conversation, cx| conversation.show_tile(tile, cx));
                    }
                })
                .detach();
            });
        })
        .detach();

        let (chats, id) = (self.chats.clone(), row.id.clone());
        cx.subscribe(panel, move |_, _, MuteToggled(muted), cx| {
            chats.read(cx).set_muted(&id, *muted, cx);
        })
        .detach();
        let (chats, id) = (self.chats.clone(), row.id.clone());
        cx.subscribe(panel, move |_, _, DisappearingChosen(timer), cx| {
            chats.read(cx).set_disappearing(&id, *timer, cx);
        })
        .detach();
    }
}

/// Hands the profile of group `chat` the tags `messages` keeps.
fn show_tags(messages: &Entity<MessageLog>, chat: &ChatId, cx: &mut Context<ProfilePanel>) {
    let reading = messages.read(cx).member_tags(chat, cx);
    cx.spawn(async move |panel, cx| {
        let tags = reading.await;
        let _ = panel.update(cx, |panel, cx| panel.set_member_tags(tags, cx));
    })
    .detach();
}
