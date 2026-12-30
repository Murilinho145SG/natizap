//! The lists the phone keeps chats in, shown as chips over the chat list.

use std::sync::Arc;

use gpui::{Context, Entity, SharedString, Task};
use natizap_protocol::whatsapp_rust::prelude::EventKind;
use natizap_protocol::{ActionError, ChatId, PhoneList, Protocol};

use crate::list::{ChatList, ChatRow, Input};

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

/// Puts the chat known by `addresses`, the one it is filed under first,
/// in the list `id` among `lists`, or takes it out.
pub(crate) fn set_listed(lists: &mut [PhoneList], id: &str, addresses: &[ChatId], listed: bool) {
    let Some(list) = lists.iter_mut().find(|list| list.id == id) else {
        return;
    };
    list.chats.retain(|chat| !addresses.contains(chat));
    if listed {
        list.chats.extend(addresses.first().cloned());
    }
}

impl ChatList {
    /// Puts `row`'s chat in the phone's list `id`, or takes it out: here
    /// at once, and on the account's other devices.
    pub(crate) fn set_in_list(
        &self,
        row: &ChatRow,
        id: &SharedString,
        listed: bool,
        cx: &mut Context<Self>,
    ) {
        let addresses = row.addresses.to_vec();
        self.send(Input::Listed {
            list: id.to_string(),
            addresses: addresses.clone(),
            listed,
        });
        let protocol = self.protocol.read(cx);
        let filing = protocol.set_in_list(id.to_string(), addresses, listed, cx);
        cx.spawn(async move |this, cx| {
            let Err(error) = filing.await else {
                return;
            };
            tracing::warn!(%error, listed, "chat list not changed");
            // Back to what the phone still has.
            let Ok(reading) = this.update(cx, |list, cx| list.protocol.read(cx).chat_lists(cx))
            else {
                return;
            };
            let Ok(lists) = reading.await else {
                return;
            };
            let _ = this.update(cx, |list, _| list.send(Input::Lists(lists)));
        })
        .detach();
    }

    /// Makes a list called `name`, empty, on all the account's devices.
    /// Resolves to its id once WhatsApp has it.
    pub(crate) fn make_list(
        &self,
        name: String,
        cx: &mut Context<Self>,
    ) -> Task<Result<SharedString, ActionError>> {
        let making = self.protocol.read(cx).create_list(name, cx);
        cx.spawn(async move |this, cx| {
            let list = making.await?;
            let id = SharedString::from(list.id.clone());
            let _ = this.update(cx, |chats, _| chats.send(Input::ListMade(list)));
            Ok(id)
        })
    }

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

    use super::{lists_of, set_listed};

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

    #[test]
    fn a_chat_joins_a_list_once_and_leaves_it_under_every_address() {
        let mut lists = [PhoneList {
            id: "1".into(),
            name: "Work".into(),
            chats: vec![ChatId::new("9@lid"), ChatId::new("8@lid")],
        }];
        let ana = [ChatId::new("5511@s.whatsapp.net"), ChatId::new("9@lid")];
        set_listed(&mut lists, "1", &ana, true);
        assert_eq!(lists[0].chats, [ChatId::new("8@lid"), ana[0].clone()]);
        set_listed(&mut lists, "1", &ana, false);
        assert_eq!(lists[0].chats, [ChatId::new("8@lid")]);
    }
}
