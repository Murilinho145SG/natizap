//! What the chat list shows from the conversation, and what its
//! right-click menu changes beyond the list: the messages of a chat
//! cleared or deleted, and the open chat's header.

use gpui::{Context, Entity};
use natizap_chats::{ChatForgotten, ChatList, ChatListView};
use natizap_messages::{ConversationView, DraftsChanged, MessageLog, Pane};

use super::Root;

impl Root {
    /// Shows in the list what was written in each chat and not sent, as
    /// on the phone.
    pub(super) fn share_drafts(
        conversation: &Entity<ConversationView>,
        chat_list: &Entity<ChatListView>,
        cx: &mut Context<Self>,
    ) {
        let chat_list = chat_list.clone();
        cx.subscribe(conversation, move |_, _, DraftsChanged(drafts), cx| {
            chat_list.update(cx, |list, cx| list.set_drafts(drafts.clone(), cx));
        })
        .detach();
    }

    /// Forgets the messages of chats cleared or deleted from the list,
    /// closing a deleted one that is open, and keeps the open chat's
    /// header told whether it is muted, wherever that changed.
    pub(super) fn follow_list_menu(
        chat_list: &Entity<ChatListView>,
        chats: &Entity<ChatList>,
        messages: &Entity<MessageLog>,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe(chat_list, |root, _, forgotten: &ChatForgotten, cx| {
            let shows = |pane| {
                root.messages.read(cx).open_chat(pane).is_some_and(|open| {
                    forgotten
                        .addresses
                        .iter()
                        .any(|address| open.addresses.contains(address))
                })
            };
            let (main, side) = (shows(Pane::Main), shows(Pane::Side));
            root.messages
                .read(cx)
                .forget(&forgotten.addresses, forgotten.deleted);
            if forgotten.deleted && side {
                root.messages
                    .update(cx, |log, cx| log.close(Pane::Side, cx));
            }
            if forgotten.deleted && main {
                root.close_chat(cx);
            }
        })
        .detach();

        let messages = messages.clone();
        cx.observe(chats, move |_, chats, cx| {
            for pane in [Pane::Main, Pane::Side] {
                let Some(open) = messages.read(cx).open_chat(pane) else {
                    continue;
                };
                let list = chats.read(cx);
                let muted = list
                    .rows()
                    .iter()
                    .chain(list.archived().iter())
                    .find(|row| row.id == open.id)
                    .map(|row| row.muted);
                if let Some(muted) = muted.filter(|muted| *muted != open.muted) {
                    messages.update(cx, |log, cx| log.set_muted(pane, muted, cx));
                }
            }
        })
        .detach();
    }
}
