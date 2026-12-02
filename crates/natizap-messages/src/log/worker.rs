//! The message store's worker: off the UI thread, it files every change and
//! rebuilds the rows of the chats on screen when they are affected.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Local;
use natizap_protocol::whatsapp_rust::prelude::Event;
use natizap_protocol::{Account, Anchor, ChatId, ContentKind, Ringing, Unread};

use super::{Aside, Input, OpenChat, Output, Pane, Pinned, SHOWN_MESSAGES};
use crate::items::{Members, Summary, items};
use crate::media::{fetch_on_sight, posters_on_sight};
use crate::message::{Message, MessageChange};
use crate::poll::Addons;
use crate::store::MessageStore;
use crate::sync::Sync;

/// One chat on screen, as the worker keeps it.
struct Seat {
    chat: OpenChat,
    /// How far back the chat shows, past its newest messages: to a message
    /// the user asked to go to.
    reach: Option<i64>,
    members: Members,
    /// Just opened: its rows are read, and its unread messages
    /// acknowledged.
    opened: bool,
    /// Something in it changed: its rows are read again.
    refresh: bool,
}

/// Stores incoming changes and rebuilds the rows of the chats on screen,
/// one per pane, when they are affected, off the UI thread.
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
    let mut seats: [Option<Seat>; Pane::COUNT] = Default::default();
    let mut names = Arc::default();
    // Chats whose missing media was asked for, once per launch.
    let mut asked: HashSet<ChatId> = HashSet::new();
    let mut translating = Sync::new(ringing);

    while let Ok(input) = inputs.recv().await {
        let mut arrived: Vec<(ChatId, Unread)> = Vec::new();
        let mut next = Some(input);
        while let Some(input) = next.take() {
            match input {
                Input::Close(pane) => seats[pane.index()] = None,
                Input::Refresh => seats
                    .iter_mut()
                    .flatten()
                    .for_each(|seat| seat.refresh = true),
                Input::Reach(pane, sent_at) => {
                    if let Some(seat) = &mut seats[pane.index()] {
                        seat.reach = Some(seat.reach.map_or(sent_at, |reach| reach.min(sent_at)));
                        seat.refresh = true;
                    }
                }
                Input::Open(pane, chat) => {
                    seats[pane.index()] = Some(Seat {
                        chat,
                        reach: None,
                        members: Members {
                            names: Arc::clone(&names),
                            ..Members::default()
                        },
                        opened: true,
                        refresh: false,
                    });
                }
                Input::Members(chat, known) => {
                    for seat in seats
                        .iter_mut()
                        .flatten()
                        .filter(|seat| seat.chat.id == chat)
                    {
                        seat.members = Members {
                            names: Arc::clone(&names),
                            ..known.clone()
                        };
                        seat.refresh = true;
                    }
                }
                Input::Names(known) => {
                    names = known;
                    for seat in seats.iter_mut().flatten() {
                        seat.members.names = Arc::clone(&names);
                        seat.refresh = true;
                    }
                }
                Input::Event(event) if matches!(*event, Event::LoggedOut(_)) => {
                    // Whoever links next may be a different account.
                    log_error(store.clear(), "could not clear the message store");
                    seats
                        .iter_mut()
                        .flatten()
                        .for_each(|seat| seat.refresh = true);
                }
                Input::Event(event) => {
                    let changes = translating.changes(&event);
                    let changes = store.open_votes(changes, || account.addresses());
                    for seat in seats.iter_mut().flatten() {
                        seat.refresh |= touches(&seat.chat, &changes);
                        let chat = seat.chat.id.clone();
                        arrived.extend(
                            arrivals(&seat.chat, &changes).map(|unread| (chat.clone(), unread)),
                        );
                    }
                    log_error(store.apply(&changes), "could not store messages");
                }
                Input::Aside(aside) => keep_aside(&store, &aside),
                Input::Apply(change) => {
                    for seat in seats.iter_mut().flatten() {
                        seat.refresh |= touches(&seat.chat, std::slice::from_ref(&change));
                    }
                    log_error(store.apply(&[*change]), "could not store a message");
                }
            }
            next = inputs.try_recv().ok();
        }

        let mut shown = Vec::new();
        for seat in seats.iter_mut().flatten() {
            shown.extend(show(&store, seat, &mut arrived, &mut asked));
        }
        for output in shown {
            if outputs.send(output).await.is_err() {
                return;
            }
        }
    }
}

/// What changed in `seat`'s chat: its unread messages to acknowledge,
/// among `arrived`, and its rows when they are to be read.
fn show(
    store: &MessageStore,
    seat: &mut Seat,
    arrived: &mut Vec<(ChatId, Unread)>,
    asked: &mut HashSet<ChatId>,
) -> Vec<Output> {
    let chat = &seat.chat;
    let mut shown = Vec::new();
    let mut unread: Vec<Unread> = Vec::new();
    arrived.retain(|(at, message)| {
        let mine = *at == chat.id;
        if mine {
            unread.push(message.clone());
        }
        !mine
    });
    if seat.opened && chat.unread > 0 {
        match store.latest_incoming(&chat.addresses, chat.unread) {
            Ok(messages) => unread.extend(messages),
            Err(error) => tracing::error!(%error, "could not read unread messages"),
        }
    }
    if !unread.is_empty() {
        shown.push(Output::Unread {
            chat: chat.id.clone(),
            messages: unread,
        });
    }
    if seat.opened || seat.refresh {
        let (rows, resend) = thread(store, chat, &seat.members, seat.reach);
        shown.push(rows);
        shown.extend(resend.filter(|_| asked.insert(chat.id.clone())));
    }
    seat.opened = false;
    seat.refresh = false;
    shown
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
    let rows = items(&messages, &addons, &chat.title, members).into();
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
            text: Summary::of(&message),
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
    open: &'a OpenChat,
    changes: &'a [MessageChange],
) -> impl Iterator<Item = Unread> + 'a {
    changes.iter().filter_map(move |change| match change {
        MessageChange::Received(message)
            if !message.from_me && open.addresses.contains(&message.chat) =>
        {
            Some(Unread {
                id: message.id.clone(),
                sender: message.sender.clone(),
            })
        }
        _ => None,
    })
}

fn touches(open: &OpenChat, changes: &[MessageChange]) -> bool {
    changes.iter().any(|change| {
        change
            .chat()
            .is_none_or(|chat| open.addresses.contains(chat))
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

/// Keeps what waits beside the messages: drafts, messages to send later,
/// quick replies, transcripts and reminders.
fn keep_aside(store: &MessageStore, aside: &Aside) {
    let kept = match aside {
        Aside::Draft(chat, text) => store.keep_draft(chat, text.as_deref()),
        Aside::Schedule(scheduled) => store.schedule(scheduled),
        Aside::Unschedule(id) => store.unschedule(id),
        Aside::QuickReply(word, text) => store.keep_quick_reply(word, text.as_deref()),
        Aside::Transcript(id, text) => store.keep_transcript(id, text),
        Aside::Remind(reminder) => store.remind(reminder),
        Aside::Unremind(id) => store.forget_reminder(id),
    };
    log_error(kept, "could not keep what waits beside the messages");
}
