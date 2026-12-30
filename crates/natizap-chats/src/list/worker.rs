//! The chat list's worker: off the UI thread, it folds protocol events and
//! requests into the book and the cache, and sends back a fresh snapshot.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use natizap_protocol::whatsapp_rust::prelude::Event;
use natizap_protocol::{ChatId, PersonName, PhoneList};

use super::{ChatRow, Input, Snapshot, unix_now};
use crate::book::{Chat, ChatBook};
use crate::lists::{ListChip, lists_of, set_listed};
use crate::store::ChatStore;
use crate::sync::changes;

/// Folds protocol events and requests into the book and the cache, off the
/// UI thread, and sends a fresh snapshot after each burst.
pub(super) async fn sync(
    cache_path: PathBuf,
    inputs: async_channel::Receiver<Input>,
    snapshots: async_channel::Sender<Snapshot>,
) {
    let Some(mut store) = open_store(&cache_path) else {
        return;
    };
    let mut book = store.load().unwrap_or_else(|error| {
        tracing::error!(%error, "could not read the chat cache; starting empty");
        ChatBook::default()
    });
    let mut lists = store.lists().unwrap_or_else(|error| {
        tracing::error!(%error, "could not read the chat lists");
        Vec::new()
    });
    let mut names = Arc::new(book.names());
    if snapshots
        .send(snapshot(&book, &names, &lists))
        .await
        .is_err()
    {
        return;
    }

    while let Ok(input) = inputs.recv().await {
        handle(&mut book, &mut store, &mut lists, input);
        while let Ok(input) = inputs.try_recv() {
            handle(&mut book, &mut store, &mut lists, input);
        }
        let dirty = book.take_dirty();
        if let Err(error) = store.save(&book, &dirty) {
            tracing::error!(%error, "could not update the chat cache");
        }
        if !dirty.people.is_empty() {
            names = Arc::new(book.names());
        }
        if snapshots
            .send(snapshot(&book, &names, &lists))
            .await
            .is_err()
        {
            return;
        }
    }
}

fn handle(book: &mut ChatBook, store: &mut ChatStore, lists: &mut Vec<PhoneList>, input: Input) {
    match input {
        Input::Event(event) if matches!(*event, Event::LoggedOut(_)) => {
            // Whoever links next may be a different account.
            *book = ChatBook::default();
            lists.clear();
            if let Err(error) = store.clear() {
                tracing::error!(%error, "could not clear the chat cache");
            }
        }
        Input::Event(event) => {
            for change in changes(&event) {
                book.apply(change);
            }
        }
        Input::Open(id) => book.set_open(id.as_ref()),
        Input::Change(change) => book.apply(change),
        Input::Lists(fresh) if fresh != *lists => {
            *lists = fresh;
            keep_lists(store, lists);
        }
        Input::Lists(_) => {}
        Input::ListMade(list) => {
            // The phone's own word of it may have come first.
            if lists.iter().all(|known| known.id != list.id) {
                lists.push(list);
                keep_lists(store, lists);
            }
        }
        Input::Listed {
            list,
            addresses,
            listed,
        } => {
            set_listed(lists, &list, &addresses, listed);
            keep_lists(store, lists);
        }
    }
}

fn keep_lists(store: &mut ChatStore, lists: &[PhoneList]) {
    if let Err(error) = store.save_lists(lists) {
        tracing::error!(%error, "could not keep the chat lists");
    }
}

fn open_store(path: &Path) -> Option<ChatStore> {
    ChatStore::open(path)
        .or_else(|error| {
            // The list still works without a cache; it just starts empty
            // next time.
            tracing::error!(%error, path = %path.display(), "could not open the chat cache");
            ChatStore::in_memory()
        })
        .inspect_err(|error| tracing::error!(%error, "could not create an in-memory chat cache"))
        .ok()
}

fn snapshot(
    book: &ChatBook,
    names: &Arc<HashMap<ChatId, PersonName>>,
    lists: &[PhoneList],
) -> Snapshot {
    let now = unix_now();
    let addresses = book.addresses();
    let rows = |chats: Vec<&Chat>| -> Arc<[ChatRow]> {
        chats
            .into_iter()
            .map(|chat| {
                let aliases = addresses.get(&chat.id).map_or(&[][..], Vec::as_slice);
                let mut row = ChatRow::new(book, chat, aliases, now);
                row.lists = lists_of(lists, &row.addresses);
                row
            })
            .collect()
    };
    Snapshot {
        rows: rows(book.listed()),
        archived: rows(book.archived()),
        locked: rows(book.locked()),
        names: names.clone(),
        lists: ListChip::of(lists),
    }
}
