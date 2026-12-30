//! Searching every chat from the chat list: what is typed goes to the
//! messages' search, its results show under the chats, and a result opens
//! its message.

use gpui::{AppContext as _, Context, Entity, SharedString};
use natizap_chats::{ChatList, ChatListView, QueryChanged};
use natizap_messages::{MessageLog, MessageSearch, SearchHitOpened};
use natizap_protocol::ChatId;

use super::Root;

impl Root {
    /// Hands the chat list the messages' search, keeps it told of what is
    /// typed and what chats are called, and opens a result.
    pub(super) fn search_messages(
        chat_list: &Entity<ChatListView>,
        chats: &Entity<ChatList>,
        messages: &Entity<MessageLog>,
        cx: &mut Context<Self>,
    ) {
        let search = cx.new(|_| MessageSearch::new(messages.clone()));
        chat_list.update(cx, |list, cx| {
            list.set_message_results(search.clone().into(), cx);
        });

        let typed = search.clone();
        cx.subscribe(chat_list, move |_, _, QueryChanged(query), cx| {
            typed.update(cx, |search, cx| search.set_query(query, cx));
        })
        .detach();

        let naming = search.clone();
        cx.observe(chats, move |_, chats, cx| {
            let titles = chats.read(cx).titles();
            let hidden = chats.read(cx).locked_addresses();
            naming.update(cx, |search, cx| {
                search.set_titles(titles, cx);
                search.set_hidden(hidden, cx);
            });
        })
        .detach();

        cx.subscribe(&search, |root, _, hit: &SearchHitOpened, cx| {
            root.open_message(&hit.chat, hit.id.clone(), hit.sent_at, cx);
        })
        .detach();
    }

    /// Goes to message `id` of `chat`, sent at `sent_at`, in the focused
    /// pane.
    pub(super) fn open_message(
        &mut self,
        chat: &ChatId,
        id: SharedString,
        sent_at: i64,
        cx: &mut Context<Self>,
    ) {
        let addresses = {
            let chats = self.chats.read(cx);
            chats
                .rows()
                .iter()
                .chain(chats.archived().iter())
                .find(|row| row.id == *chat || row.addresses.contains(chat))
                .map_or_else(|| vec![chat.clone()], |row| row.addresses.to_vec())
        };
        self.focused_view().update(cx, |conversation, cx| {
            conversation.go_to(id, sent_at, addresses, cx);
        });
    }
}
