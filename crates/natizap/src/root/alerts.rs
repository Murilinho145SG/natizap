//! The list of messages that held an alert word: the notifier says which,
//! the message store what they say and the chat list whose they are.

use std::collections::HashSet;

use gpui::{App, AppContext as _, Context, Entity, SharedString, Window};
use natizap_chats::ChatList;
use natizap_messages::{MessageLog, MessageRecord};
use natizap_notifications::{
    AlertMatchOpened, AlertMatches, AlertMatchesClosed, MatchedMessage, Notifier,
};
use natizap_protocol::{ChatId, PersonName};
use natizap_ui::Tr as _;

use super::{Place, Root};

impl Root {
    /// Shows the list, or closes it when it is open, as the shortcut is
    /// pressed again.
    pub(super) fn toggle_alert_matches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings = None;
        if self
            .dialog
            .take()
            .is_some_and(|open| open.downcast::<AlertMatches>().is_ok())
        {
            self.restore_focus(window, cx);
            cx.notify();
            return;
        }
        let (notifier, chats, messages) = (
            self.notifier.clone(),
            self.chats.clone(),
            self.messages.clone(),
        );
        let shown = notifier.clone();
        let list = cx.new(|cx| AlertMatches::new(shown, window, cx));
        // A message is heard before it is stored, and a chat can be locked
        // or a message deleted while the list shows.
        list.update(cx, |_, cx| {
            let (chat_list, log) = (chats.clone(), messages.clone());
            cx.observe(&notifier, move |_, notifier, cx| {
                fill(&notifier, &chat_list, &log, cx);
            })
            .detach();
            let (heard, log) = (notifier.clone(), messages.clone());
            cx.observe(&chats, move |_, chats, cx| {
                fill(&heard, &chats, &log, cx);
            })
            .detach();
            let (heard, chat_list) = (notifier.clone(), chats.clone());
            cx.observe(&messages, move |_, messages, cx| {
                fill(&heard, &chat_list, &messages, cx);
            })
            .detach();
        });
        list.update(cx, |_, cx| fill(&notifier, &chats, &messages, cx));
        cx.subscribe_in(
            &list,
            window,
            |root, _, opened: &AlertMatchOpened, window, cx| {
                root.dialog = None;
                root.close_own_profile(cx);
                root.turn_to(Place::Chats, cx);
                root.open_message(&opened.chat, opened.id.clone(), opened.sent_at, cx);
                root.restore_focus(window, cx);
                cx.notify();
            },
        )
        .detach();
        cx.subscribe_in(
            &list,
            window,
            |root, _, _: &AlertMatchesClosed, window, cx| {
                root.dialog = None;
                root.restore_focus(window, cx);
                cx.notify();
            },
        )
        .detach();
        self.dialog = Some(list.into());
        cx.notify();
    }
}

/// Hands the list the messages `notifier` found, as they are now.
fn fill(
    notifier: &Entity<Notifier>,
    chats: &Entity<ChatList>,
    messages: &Entity<MessageLog>,
    cx: &mut Context<AlertMatches>,
) {
    let matches = notifier.read(cx).matches();
    let ids: Vec<String> = matches.iter().map(|found| found.id.clone()).collect();
    let heard: HashSet<ChatId> = matches.iter().map(|found| found.chat.clone()).collect();
    let addresses: Vec<ChatId> = {
        let chats = chats.read(cx);
        let locked = chats.locked_addresses();
        chats
            .addresses_of(&heard)
            .into_iter()
            .filter(|address| !locked.contains(address))
            .collect()
    };
    let reading = messages.read(cx).records(addresses, ids, cx);
    let chats = chats.clone();
    cx.spawn(async move |list, cx| {
        let records = reading.await;
        let _ = list.update(cx, |list, cx| {
            let found = matched(records, &chats, cx);
            list.set_messages(found, cx);
        });
    })
    .detach();
}

/// `records` with what their chats and authors are called; those deleted
/// since, or with nothing to read, are left out, and so are those of a
/// chat locked while they were read.
fn matched(records: Vec<MessageRecord>, chats: &Entity<ChatList>, cx: &App) -> Vec<MatchedMessage> {
    let chats = chats.read(cx);
    let (titles, locked) = (chats.titles(), chats.locked_addresses());
    records
        .into_iter()
        .filter(|record| !locked.contains(&record.chat))
        .filter_map(|record| {
            let text = record.text?;
            let title = titles.get(&record.chat).cloned().unwrap_or_else(|| {
                record
                    .chat
                    .phone_number()
                    .map_or_else(|| cx.tr("Someone").into(), SharedString::from)
            });
            let author = record
                .sender
                .filter(|_| record.chat.is_group())
                .map(|sender| {
                    let known = PersonName::among(chats.names(), [&sender]);
                    known
                        .saved
                        .or(known.chosen)
                        .or(record.author)
                        .or_else(|| sender.phone_number())
                        .map_or_else(|| cx.tr("Someone").into(), SharedString::from)
                });
            Some(MatchedMessage {
                chat: record.chat,
                id: record.id.into(),
                title,
                author,
                text,
                sent_at: record.sent_at,
            })
        })
        .collect()
}
