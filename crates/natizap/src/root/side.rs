//! A second chat read beside the first: the list's Open beside (or a
//! Ctrl+click) puts it there, and its own header closes it.

use gpui::prelude::*;
use gpui::{Context, Entity, Window};
use natizap_chats::{ChatList, ChatListView, ChatOpenedBeside, ChatRow};
use natizap_messages::{
    ChatClosed, ConversationView, MessageLog, MuteRequested, OpenChat, Pane, PlayRequested,
};
use natizap_player::PlayerView;
use natizap_profiles::ProfilePictures;

use super::Root;

/// The pane a chat read beside the first one shows in.
pub(super) const BESIDE: Pane = Pane::numbered(1);

/// The chat `row` shows, as the conversation opens it.
pub(super) fn open_chat(row: &ChatRow) -> OpenChat {
    OpenChat {
        id: row.id.clone(),
        verified: row.verified,
        addresses: row.addresses.to_vec(),
        title: row.title.clone(),
        unread: row.unread,
        muted: row.muted,
    }
}

impl Root {
    /// Plays the videos `conversation` asks for on a player of their own.
    pub(super) fn play_videos(
        conversation: &Entity<ConversationView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe_in(
            conversation,
            window,
            |_, conversation, play: &PlayRequested, window, cx| {
                let player = cx.new(|cx| PlayerView::new(&play.file, window, cx));
                conversation.update(cx, |conversation, cx| {
                    conversation.show_player(&play.message_id, player.into(), cx);
                });
            },
        )
        .detach();
    }

    /// Wires the conversation beside the main one as that one is: videos,
    /// drafts, contacts, profiles, its menu and its close button; and the
    /// chats the list asks to open there.
    pub(super) fn side_conversation(
        side: &Entity<ConversationView>,
        chat_list: &Entity<ChatListView>,
        chats: &Entity<ChatList>,
        messages: &Entity<MessageLog>,
        pictures: &Entity<ProfilePictures>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe(chat_list, |root, _, ChatOpenedBeside(row), cx| {
            root.open_beside(row, cx);
        })
        .detach();
        cx.subscribe(side, |root, _, _: &ChatClosed, cx| {
            root.messages.update(cx, |log, cx| log.close(BESIDE, cx));
        })
        .detach();
        cx.subscribe(side, |root, _, MuteRequested(muted), cx| {
            let Some(chat) = root.messages.read(cx).open_chat(BESIDE).cloned() else {
                return;
            };
            root.chats.read(cx).set_muted(&chat.id, *muted, cx);
            root.messages
                .update(cx, |log, cx| log.set_muted(BESIDE, *muted, cx));
        })
        .detach();
        Self::play_videos(side, window, cx);
        Self::open_profiles(side, window, cx);
        Self::open_numbers(side, cx);
        Self::share_drafts(side, chat_list, cx);
        Self::share_contacts(side, BESIDE, messages, chats, pictures, window, cx);
    }

    /// Reads `row`'s chat beside the one on screen; with none on screen,
    /// opens it as usual, and one already there is not opened twice.
    fn open_beside(&mut self, row: &ChatRow, cx: &mut Context<Self>) {
        let main = self
            .messages
            .read(cx)
            .open_chat(Pane::FIRST)
            .map(|chat| chat.id.clone());
        match main {
            None => {
                self.history.visit(row.id.clone());
                self.open_chat(row, cx);
            }
            Some(main) if main == row.id => {}
            Some(_) => {
                let chat = open_chat(row);
                self.messages
                    .update(cx, |log, cx| log.open(BESIDE, chat, cx));
            }
        }
        cx.notify();
    }

    /// Closes the open chat: the one read beside it takes its place, or
    /// none is left on screen.
    pub(super) fn close_chat(&mut self, cx: &mut Context<Self>) {
        self.profile = None;
        if let Some(beside) = self.messages.read(cx).open_chat(BESIDE).cloned() {
            self.messages.update(cx, |log, cx| log.close(BESIDE, cx));
            self.show_chat(beside, cx);
            return;
        }
        self.chats.read(cx).open(None);
        self.messages
            .update(cx, |log, cx| log.close(Pane::FIRST, cx));
        self.chat_list.update(cx, |list, cx| list.show(None, cx));
        cx.notify();
    }

    /// Shows `chat` in the conversation, and lights it in the list.
    pub(super) fn show_chat(&mut self, chat: OpenChat, cx: &mut Context<Self>) {
        self.chats.read(cx).open(Some(chat.id.clone()));
        let id = chat.id.clone();
        self.messages
            .update(cx, |messages, cx| messages.open(Pane::FIRST, chat, cx));
        self.chat_list
            .update(cx, |list, cx| list.show(Some(&id), cx));
    }

    /// The conversation on screen and the one read beside it.
    pub(super) fn build_conversations(
        shared: &crate::accounts::Shared,
        messages: &Entity<MessageLog>,
        pictures: &Entity<ProfilePictures>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [Entity<ConversationView>; 2] {
        [Pane::FIRST, BESIDE].map(|pane| {
            cx.new(|cx| {
                let spelling = shared.spelling.clone();
                ConversationView::new(
                    messages.clone(),
                    pane,
                    pictures.clone(),
                    spelling,
                    window,
                    cx,
                )
            })
        })
    }
}
