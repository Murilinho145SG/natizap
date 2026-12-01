//! The message store's worker: off the UI thread, it files every change and
//! rebuilds the open chat's rows when they are affected.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Local;
use natizap_protocol::whatsapp_rust::prelude::Event;
use natizap_protocol::{Account, Anchor, ChatId, ContentKind, Ringing, Unread};

use super::{Aside, Input, OpenChat, Output, Pinned, SHOWN_MESSAGES};
use crate::items::{Members, items, summary};
use crate::media::{fetch_on_sight, posters_on_sight};
use crate::message::{Message, MessageChange};
use crate::poll::Addons;
use crate::store::MessageStore;
use crate::sync::Sync;

/// Stores incoming changes and rebuilds the open chat's rows when it is
/// affected, off the UI thread.
pub(super) async fn sync(
    store_path: PathBuf,
    inputs: async_channel::Receiver<Input>,
    outputs: async_channel::Sender<Output>,
    account: Account,
    ringing: Ringing,
) {
    let Some(mut store) = open_store(&store_path) else {
        return;
    };
    let mut open: Option<OpenChat> = None;
    // How far back the open chat shows, past its newest messages: to a
    // message the user asked to go to.
    let mut reach: Option<i64> = None;
    let mut members = Members::default();
    let mut names = Arc::default();
    // Chats whose missing media was asked for, once per launch.
    let mut asked: HashSet<ChatId> = HashSet::new();
    let mut translating = Sync::new(ringing);

    while let Ok(input) = inputs.recv().await {
        let mut refresh = false;
        let mut opened = false;
        let mut arrived: Vec<Unread> = Vec::new();
        let mut next = Some(input);
        while let Some(input) = next.take() {
            match input {
                Input::Close => {
                    open = None;
                    reach = None;
                }
                Input::Refresh => refresh = true,
                Input::Reach(sent_at) => {
                    reach = Some(reach.map_or(sent_at, |reach: i64| reach.min(sent_at)));
                    refresh = true;
                }
                Input::Open(chat) => {
                    open = Some(chat);
                    reach = None;
                    members = Members {
                        names: Arc::clone(&names),
                        ..Members::default()
                    };
                    opened = true;
                }
                Input::Members(chat, known) => {
                    if open.as_ref().is_some_and(|open| open.id == chat) {
                        members = Members {
                            names: Arc::clone(&names),
                            ..known
                        };
                        refresh = true;
                    }
                }
                Input::Names(known) => {
                    names = known;
                    members.names = Arc::clone(&names);
                    refresh = true;
                }
                Input::Event(event) if matches!(*event, Event::LoggedOut(_)) => {
                    // Whoever links next may be a different account.
                    log_error(store.clear(), "could not clear the message store");
                    refresh = true;
                }
                Input::Event(event) => {
                    let changes = translating.changes(&event);
                    let changes = store.open_votes(changes, || account.addresses());
                    refresh |= touches(open.as_ref(), &changes);
                    arrived.extend(arrivals(open.as_ref(), &changes));
                    log_error(store.apply(&changes), "could not store messages");
                }
                Input::Aside(aside) => keep_aside(&store, &aside),
                Input::Apply(change) => {
                    refresh |= touches(open.as_ref(), std::slice::from_ref(&change));
                    log_error(store.apply(&[*change]), "could not store a message");
                }
            }
            next = inputs.try_recv().ok();
        }

        let Some(chat) = open.as_ref() else { continue };
        if opened && chat.unread > 0 {
            match store.latest_incoming(&chat.addresses, chat.unread) {
                Ok(messages) => arrived.extend(messages),
                Err(error) => tracing::error!(%error, "could not read unread messages"),
            }
        }
        if !arrived.is_empty() {
            let output = Output::Unread {
                chat: chat.id.clone(),
                messages: arrived,
            };
            if outputs.send(output).await.is_err() {
                return;
            }
        }
        if opened || refresh {
            let (thread, resend) = thread(&store, chat, &members, reach);
            if outputs.send(thread).await.is_err() {
                return;
            }
            if let Some(resend) = resend.filter(|_| asked.insert(chat.id.clone()))
                && outputs.send(resend).await.is_err()
            {
                return;
            }
        }
    }
}

/// Messages shown before one the user went to, so it does not open at the
/// very top of the chat.
const REACH_CONTEXT: usize = 20;

/// The open chat's rows and what they need fetched, read from `store`, and
/// the request for media its messages were filed without.
fn thread(
    store: &MessageStore,
    chat: &OpenChat,
    members: &Members,
    reach: Option<i64>,
) -> (Output, Option<Output>) {
    let reached = reach
        .and_then(|sent_at| {
            store
                .count_since(&chat.addresses, sent_at)
                .inspect_err(|error| tracing::error!(%error, "could not count messages"))
                .ok()
        })
        .map_or(0, |count| count + REACH_CONTEXT);
    let messages = store
        .latest(&chat.addresses, SHOWN_MESSAGES.max(reached))
        .unwrap_or_else(|error| {
            tracing::error!(%error, "could not read messages");
            Vec::new()
        });
    let reactions = store.reactions(&messages).unwrap_or_else(|error| {
        tracing::error!(%error, "could not read reactions");
        HashMap::new()
    });
    let votes = store.votes(&messages).unwrap_or_else(|error| {
        tracing::error!(%error, "could not read votes");
        HashMap::new()
    });
    let addons = Addons {
        reactions: &reactions,
        votes: &votes,
    };
    let rows = items(&messages, &addons, &chat.title, members, Local::now()).into();
    let resend = resend(&messages);
    let fetch = fetch_on_sight(&messages);
    let posters = posters_on_sight(&messages);
    let pinned = store
        .pinned(&chat.addresses, Local::now().timestamp())
        .unwrap_or_else(|error| {
            tracing::error!(%error, "could not read the pinned message");
            None
        })
        .map(|message| Pinned {
            id: message.id.clone().into(),
            text: summary(&message).into(),
        });
    let thread = Output::Thread {
        chat: chat.id.clone(),
        items: rows,
        fetch,
        posters,
        pinned,
    };
    (thread, resend)
}

/// Asks for the messages from the oldest to the newest of `messages`
/// (oldest first) that should carry media, contacts or a poll but were
/// filed without them,
/// counting back from the message after them.
fn resend(messages: &[Message]) -> Option<Output> {
    let lacking = |message: &Message| {
        let media = matches!(
            message.kind,
            ContentKind::Photo
                | ContentKind::Video
                | ContentKind::Sticker
                | ContentKind::Audio
                | ContentKind::VoiceMessage
                | ContentKind::Document
        );
        let extra = matches!(message.kind, ContentKind::Contact | ContentKind::Poll);
        !message.deleted
            && ((media && message.media.is_none()) || (extra && message.extra.is_none()))
    };
    let oldest = messages.iter().position(lacking)?;
    let newest = messages.iter().rposition(lacking)?;
    let anchor = messages.get(newest + 1)?;
    // The phone answers at most 50 at a time.
    let count = u8::try_from(newest + 1 - oldest).unwrap_or(u8::MAX).min(50);
    Some(Output::Resend {
        chat: anchor.chat.clone(),
        before: Anchor {
            id: anchor.id.clone(),
            from_me: anchor.from_me,
            sent_at: anchor.sent_at,
        },
        count,
    })
}

/// Messages others sent to the chat on screen: read as they arrive.
fn arrivals<'a>(
    open: Option<&'a OpenChat>,
    changes: &'a [MessageChange],
) -> impl Iterator<Item = Unread> + 'a {
    changes.iter().filter_map(move |change| match change {
        MessageChange::Received(message)
            if !message.from_me && open?.addresses.contains(&message.chat) =>
        {
            Some(Unread {
                id: message.id.clone(),
                sender: message.sender.clone(),
            })
        }
        _ => None,
    })
}

fn touches(open: Option<&OpenChat>, changes: &[MessageChange]) -> bool {
    open.is_some_and(|open| {
        changes.iter().any(|change| {
            change
                .chat()
                .is_none_or(|chat| open.addresses.contains(chat))
        })
    })
}

fn open_store(path: &Path) -> Option<MessageStore> {
    MessageStore::open(path)
        .or_else(|error| {
            // Conversations still work for this session without the file.
            tracing::error!(%error, path = %path.display(), "could not open the message store");
            MessageStore::in_memory()
        })
        .inspect_err(|error| tracing::error!(%error, "could not create an in-memory store"))
        .ok()
}

fn log_error(result: rusqlite::Result<()>, context: &str) {
    if let Err(error) = result {
        tracing::error!(%error, "{context}");
    }
}

/// Keeps what waits beside the messages: drafts, messages to send later
/// and quick replies.
fn keep_aside(store: &MessageStore, aside: &Aside) {
    let kept = match aside {
        Aside::Draft(chat, text) => store.keep_draft(chat, text.as_deref()),
        Aside::Schedule(scheduled) => store.schedule(scheduled),
        Aside::Unschedule(id) => store.unschedule(id),
        Aside::QuickReply(word, text) => store.keep_quick_reply(word, text.as_deref()),
        Aside::Transcript(id, text) => store.keep_transcript(id, text),
    };
    log_error(kept, "could not keep a draft or a scheduled message");
}
