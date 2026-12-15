//! The lists the phone keeps chats in, shown as chips over the chat list.

use std::sync::Arc;

use gpui::{Context, Entity, SharedString, Task};
use natizap_protocol::whatsapp_rust::prelude::EventKind;
use natizap_protocol::{ChatId, PhoneList, Protocol};

use crate::list::{ChatList, Input};

/// When the lists may have changed: on each connection, once what came
/// in while away is in, and whenever the phone edits one or files a chat.
const LIST_EVENTS: &[EventKind] = &[
    EventKind::OfflineSyncCompleted,
    EventKind::LabelEditUpdate,
    EventKind::LabelAssociationUpdate,
];

/// A list the phone keeps, as its chip names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListChip {
    pub(crate) id: SharedString,
    pub(crate) name: SharedString,
}

impl ListChip {
    pub(crate) fn of(lists: &[PhoneList]) -> Arc<[Self]> {
        lists
            .iter()
            .map(|list| Self {
                id: list.id.clone().into(),
                name: list.name.clone().into(),
            })
            .collect()
    }
}

/// The ids of the lists among `lists` that hold the chat filed under any
/// of `addresses`.
pub(crate) fn lists_of(lists: &[PhoneList], addresses: &[ChatId]) -> Arc<[SharedString]> {
    lists
        .iter()
        .filter(|list| list.chats.iter().any(|chat| addresses.contains(chat)))
        .map(|list| SharedString::from(list.id.clone()))
        .collect()
}

impl ChatList {
    /// Reads the phone's lists whenever they may have changed, and hands
    /// them to the worker to keep and to file the chats under.
    pub(crate) fn follow_lists(protocol: &Entity<Protocol>, cx: &mut Context<Self>) -> Task<()> {
        let events = protocol.read(cx).subscribe(LIST_EVENTS);
        cx.spawn(async move |this, cx| {
            while events.recv().await.is_ok() {
                // A full sync files every chat one event at a time: one
                // reading answers all those already in.
                while events.try_recv().is_ok() {}
                let Ok(reading) = this.update(cx, |list, cx| list.protocol.read(cx).chat_lists(cx))
                else {
                    break;
                };
                match reading.await {
                    Ok(lists) => {
                        let sent = this.update(cx, |list, _| list.send(Input::Lists(lists)));
                        if sent.is_err() {
                            break;
                        }
                    }
                    Err(error) => tracing::warn!(%error, "could not read the chat lists"),
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use natizap_protocol::{ChatId, PhoneList};

    use super::lists_of;

    #[test]
    fn a_chat_is_in_a_list_by_any_of_its_addresses() {
        let lists = [
            PhoneList {
                id: "1".into(),
                name: "Work".into(),
                chats: vec![ChatId::new("9@lid")],
            },
            PhoneList {
                id: "2".into(),
                name: "Family".into(),
                chats: vec![ChatId::new("5511@s.whatsapp.net")],
            },
        ];
        let ana = [ChatId::new("5511@s.whatsapp.net"), ChatId::new("9@lid")];
        assert_eq!(&*lists_of(&lists, &ana), ["1", "2"]);
        assert_eq!(&*lists_of(&lists, &[ChatId::new("7@lid")]), [] as [&str; 0]);
    }
}
