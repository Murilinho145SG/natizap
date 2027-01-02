use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{App, AppContext as _, Context, Entity, EventEmitter, SharedString, Task};
use natizap_ocr::TextModels;
use natizap_protocol::whatsapp_rust::prelude::Event;
use natizap_protocol::whatsapp_rust::types::events::EventKind;
use natizap_protocol::{
    Anchor, ChatId, ContentKind, PersonName, Protocol, Received, Typing, Unread,
};
use natizap_speech::SpeechModel;

use crate::items::{Item, Members, Summary};
use crate::library::Library;
use crate::media::{Fetch, PosterJob};
use crate::message::{Message, MessageChange};
use crate::overview::{self, ChatOverview};
use crate::store::{Keeping, MessageStore, QuickReply, Reminder, Scheduled};
use crate::sync::Sync;
use crate::text_search::{Case, Kind};

mod actions;
mod backlog;
pub(crate) use backlog::Seen;
pub(crate) mod calls;
mod copies;
mod downloads;
mod forwarding;
mod gifs;
pub use forwarding::ForwardRequested;
pub(crate) use forwarding::Forwarded;
mod held;
mod keeping;
mod members;
mod older;
use held::Held;
pub(crate) use held::Parcel;
pub(crate) use older::Earlier;
use older::Older;
mod pane;
mod photos;
pub(crate) use photos::PhotoReading;
use photos::Photos;
mod prefs;
mod quick;
pub use pane::Pane;
use pane::Thread;
mod records;
mod reminders;
pub use reminders::ReminderDue;
use reminders::Reminders;
mod transcribe;
mod translate;
pub(crate) use transcribe::Transcript;
use translate::Translating;
pub(crate) use translate::Translation;
mod scheduled;
use scheduled::Schedule;
mod sending;
mod sounds;
mod summing;
mod tags;
mod typing;
mod uploads;
mod view_once;
mod worker;

pub use backlog::StoredStatus;
use downloads::{Background, Failed, Running, Then};
pub(crate) use downloads::{Download, Outside};
pub(crate) use members::Mentionable;
use prefs::ChatPrefs;
pub(crate) use prefs::{AutoDownload, Backdrop, SpeechLanguage};
pub use records::MessageRecord;
pub(crate) use typing::Typer;
pub use typing::TypingLook;
pub use uploads::FileNotSent;

use worker::sync;

/// How many of a chat's newest messages a conversation shows.
const SHOWN_MESSAGES: usize = 400;

/// The chat to show, as the chat list knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenChat {
    /// The address to send to.
    pub id: ChatId,
    /// A business WhatsApp vouches for, shown with a seal.
    pub verified: bool,
    /// Every address the chat's messages may be filed under, `id` included.
    pub addresses: Vec<ChatId>,
    /// Name to show in the header.
    pub title: SharedString,
    /// Unread messages to acknowledge when it opens.
    pub unread: u32,
    /// Notifications silenced.
    pub muted: bool,
}

/// This computer sent a message, so other views can reflect it right away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageSent {
    /// The chat it went to.
    pub chat: ChatId,
    /// What it was: text, a photo, a sticker…
    pub kind: ContentKind,
    /// Its text or caption; empty when it has none.
    pub text: String,
    /// When, in Unix seconds.
    pub sent_at: i64,
}

enum Input {
    Event(Arc<Event>),
    Open(Pane, OpenChat),
    Close(Pane),
    /// Read the open chat again, to fetch what it shows anew.
    Refresh,
    /// Show a pane's chat back to messages sent at this Unix second.
    Reach(Pane, i64),
    /// Show a pane's chat further back than it does.
    Older(Pane),
    /// Ask the phone for a chat's messages before the oldest kept here,
    /// the chat named by every address.
    FromPhone(Arc<[ChatId]>),
    Apply(Box<MessageChange>),
    /// What the open group says about its members.
    Members(ChatId, Members),
    /// What people are called.
    Names(Arc<HashMap<ChatId, PersonName>>),
    /// Something kept beside the messages, touching none.
    Aside(Aside),
    /// What to keep of messages edited or deleted from now on.
    Keep(Keeping),
}

/// What the store keeps beside the messages.
enum Aside {
    /// What was written in a chat and not sent, by the chat's address;
    /// `None` forgets it.
    Draft(String, Option<String>),
    /// A message to send later, kept until it goes.
    Schedule(Scheduled),
    /// A message sent or given up, by id.
    Unschedule(String),
    /// A quick reply saved under a word; `None` forgets the word.
    QuickReply(String, Option<String>),
    /// What a voice note says, by its message id.
    Transcript(String, String),
    /// A message to be reminded of, kept until it rings.
    Remind(Reminder),
    /// A reminder rung or given up, by its message's id.
    Unremind(String),
}

impl From<MessageChange> for Input {
    fn from(change: MessageChange) -> Self {
        Self::Apply(Box::new(change))
    }
}

enum Output {
    Thread {
        chat: ChatId,
        items: Arc<[Item]>,
        fetch: Vec<Fetch>,
        posters: Vec<PosterJob>,
        pinned: Arc<[Pinned]>,
        /// Where the messages before these are.
        older: Older,
    },
    Unread {
        chat: ChatId,
        messages: Vec<Unread>,
    },
    /// The phone is asked for messages of a chat again: those on screen
    /// filed without their media, or those before the oldest shown.
    Resend {
        chat: ChatId,
        before: Anchor,
        count: u8,
    },
}

/// Every message natizap has, and the one conversation on screen.
///
/// Stores history and live messages off the UI thread, keeps the open chat's
/// rows current, and sends messages. Notifies observers when the open chat
/// changes or its rows do.
#[derive(Debug)]
pub struct MessageLog {
    protocol: Entity<Protocol>,
    inputs: async_channel::Sender<Input>,
    /// The chat each pane shows, and what is known of it.
    threads: HashMap<Pane, Thread>,
    sent_count: u64,
    media_dir: PathBuf,
    /// Where the maps of shared places are kept.
    maps_dir: Arc<Path>,
    store_path: PathBuf,
    /// Attachments being downloaded, by message id, with what to do with
    /// each once it lands.
    fetching: HashMap<String, Vec<Then>>,
    /// Videos whose still is being taken, by message id.
    posters: HashSet<String>,
    /// Downloads and stills that failed, by message id: kept out of the
    /// above until the connection comes back, then tried again.
    failed: Failed,
    /// Attachments downloaded without being asked for, a few at a time.
    background: Background,
    /// How much of each attachment downloading arrived, and its size, by
    /// message id.
    receiving: HashMap<String, (Received, u64)>,
    /// The downloads under way, by message id: dropping one stops it.
    running: HashMap<String, Running>,
    /// Attachments whose download the user stopped: they wait to be asked
    /// for again instead of downloading in the background.
    stopped: HashSet<String>,
    /// What people are called, by address.
    names: Arc<HashMap<ChatId, PersonName>>,
    /// How the conversation shows who is typing.
    prefs: ChatPrefs,
    /// The chat settings file.
    settings_path: PathBuf,
    /// Who is typing or recording, in every chat.
    typing: Typing,
    /// Messages waiting to go out later.
    schedule: Schedule,
    /// Messages the user asked to be reminded of.
    reminders: Reminders,
    /// Texts saved under a short word.
    quick_replies: Vec<QuickReply>,
    /// A message waiting a moment before it goes, to be taken back.
    held: Option<Held>,
    /// The speech model voice notes are transcribed with.
    speech: SpeechModel,
    /// What voice notes say, by message id.
    transcripts: Arc<HashMap<String, Transcript>>,
    /// Photos read, so a search finds them by their words.
    photos: Photos,
    /// Messages translated, and the models translating them.
    translating: Translating,
    _tasks: [Task<()>; 8],
}

impl EventEmitter<MessageSent> for MessageLog {}
impl EventEmitter<SoundReady> for MessageLog {}
impl EventEmitter<PictureReady> for MessageLog {}
impl EventEmitter<ForwardRequested> for MessageLog {}
impl EventEmitter<ReminderDue> for MessageLog {}

/// A message pinned in the open chat, as the bar over the messages shows
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pinned {
    pub(crate) id: SharedString,
    pub(crate) from_me: bool,
    /// Who wrote it, in groups, unless `from_me`.
    pub(crate) sender: Option<ChatId>,
    pub(crate) sent_at: i64,
    pub(crate) text: Summary,
}

/// A photo asked for to make a sticker of is on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PictureReady {
    pub(crate) message_id: String,
    pub(crate) file: PathBuf,
}

/// A voice note or audio file asked to play finished downloading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SoundReady {
    pub(crate) message_id: String,
    pub(crate) file: PathBuf,
}

impl MessageLog {
    /// Follows `protocol`'s message events, storing messages at `store_path`
    /// and downloaded attachments in `media_dir`; the speech model voice
    /// notes are transcribed with, and the models photos are read with, go
    /// in `models_dir`.
    pub fn new(
        protocol: Entity<Protocol>,
        store_path: PathBuf,
        media_dir: PathBuf,
        settings_path: PathBuf,
        models_dir: &Path,
        cx: &mut Context<Self>,
    ) -> Self {
        let (inputs_tx, inputs) = async_channel::unbounded();
        let (outputs_tx, outputs) = async_channel::unbounded();

        let events = protocol.read(cx).subscribe(&Sync::events());
        let forward_tx = inputs_tx.clone();
        let forward = cx.background_spawn(async move {
            while let Ok(event) = events.recv().await {
                if forward_tx.send(Input::Event(event)).await.is_err() {
                    break;
                }
            }
        });
        let account = protocol.read(cx).account();
        let ringing = protocol.read(cx).ringing();
        let sync = cx.background_spawn(sync(
            store_path.clone(),
            inputs,
            outputs_tx,
            account,
            ringing,
        ));
        let presence = protocol.read(cx).subscribe(&[
            EventKind::Presence,
            EventKind::ChatPresence,
            EventKind::Messages,
        ]);
        let seen = cx.spawn(async move |this, cx| {
            while let Ok(event) = presence.recv().await {
                let followed = this.update(cx, |log, cx| {
                    // Every chat's typing is kept, for a chat opened while
                    // someone types in it.
                    let typed = log.typing.hear(&event);
                    let mut seen = false;
                    for thread in log.threads.values_mut() {
                        seen |= thread.seen.follow(&event, &thread.open.addresses);
                    }
                    if typed || seen {
                        cx.notify();
                    }
                });
                if followed.is_err() {
                    break;
                }
            }
        });
        let retry = Self::retry_when_connected(&protocol, cx);
        let apply = cx.spawn(async move |this, cx| {
            while let Ok(output) = outputs.recv().await {
                if this.update(cx, |log, cx| log.receive(output, cx)).is_err() {
                    break;
                }
            }
        });

        let scheduler = Self::run_schedule(store_path.clone(), cx);
        let quick = Self::load_quick_replies(store_path.clone(), cx);
        let transcribed = Self::load_transcripts(store_path.clone(), cx);
        let mut log = Self {
            protocol,
            inputs: inputs_tx,
            threads: HashMap::new(),
            sent_count: 0,
            maps_dir: media_dir.join("maps").into(),
            media_dir,
            store_path,
            fetching: HashMap::new(),
            posters: HashSet::new(),
            failed: Failed::default(),
            background: Background::default(),
            receiving: HashMap::new(),
            running: HashMap::new(),
            stopped: HashSet::new(),
            names: Arc::default(),
            prefs: ChatPrefs::read(&settings_path),
            settings_path,
            typing: Typing::default(),
            schedule: Schedule::default(),
            reminders: Reminders::default(),
            quick_replies: Vec::new(),
            held: None,
            speech: SpeechModel::in_dir(models_dir),
            transcripts: Arc::default(),
            photos: Photos::new(TextModels::in_dir(models_dir)),
            translating: Translating::new(models_dir),
            _tasks: [
                forward,
                sync,
                apply,
                seen,
                retry,
                scheduler,
                quick,
                transcribed,
            ],
        };
        // Before any event: the worker reads its inputs in order.
        log.send_input(Input::Keep(log.prefs.keeping));
        log.resume_reading_photos(cx);
        log
    }

    /// Attachments fail while the connection is down, and natizap shows
    /// chats before it is up: they are tried again once it is.
    fn retry_when_connected(protocol: &Entity<Protocol>, cx: &mut Context<Self>) -> Task<()> {
        let connects = protocol.read(cx).subscribe(&[EventKind::Connected]);
        cx.spawn(async move |this, cx| {
            while connects.recv().await.is_ok() {
                let reconnected = this.update(cx, |log, cx| {
                    log.retry_failed();
                    log.schedule_online(cx);
                });
                if reconnected.is_err() {
                    break;
                }
            }
        })
    }

    /// Forgets the messages filed under `addresses`, as the user cleared
    /// their chat (starred ones stay) or deleted it.
    pub fn forget(&self, addresses: &[ChatId], deleted: bool) {
        for chat in addresses {
            self.send_input(Input::from(MessageChange::Forgotten {
                chat: chat.clone(),
                keep_starred: !deleted,
            }));
        }
    }

    /// The media and starred messages of a chat filed under `addresses`,
    /// read off the UI thread.
    pub fn overview(&self, addresses: Vec<ChatId>, cx: &App) -> Task<ChatOverview> {
        let path = self.store_path.clone();
        cx.background_spawn(async move { overview::read(&path, &addresses) })
    }

    /// Everything `addresses`' chat shared: media, docs and links. Read off
    /// the UI thread.
    pub(crate) fn library(&self, addresses: Vec<ChatId>, cx: &App) -> Task<Library> {
        let (path, media_dir) = (self.store_path.clone(), self.media_dir.clone());
        cx.background_spawn(async move { Library::read(&path, &media_dir, &addresses) })
    }

    /// The messages holding `query`, newest first, at most `limit`: in
    /// `chats` when given, else in every chat. Read off the UI thread.
    pub(crate) fn search(
        &self,
        chats: Option<Vec<ChatId>>,
        query: String,
        case: Case,
        kind: Kind,
        limit: usize,
        cx: &App,
    ) -> Task<Vec<Message>> {
        let path = self.store_path.clone();
        cx.background_spawn(async move {
            let found = MessageStore::open(&path)
                .and_then(|store| store.search(chats.as_deref(), &query, case, kind, limit));
            found.unwrap_or_else(|error| {
                tracing::warn!(%error, "could not search the messages");
                Vec::new()
            })
        })
    }

    /// Names people by `names`, by address, where their messages do not:
    /// the address book's names, and those people chose that older
    /// messages lack.
    pub fn set_names(&mut self, names: Arc<HashMap<ChatId, PersonName>>, cx: &mut Context<Self>) {
        self.names = Arc::clone(&names);
        self.send_input(Input::Names(names));
        cx.notify();
    }

    fn send_input(&self, input: Input) {
        // The channel is unbounded and the worker lives as long as `self`.
        if self.inputs.try_send(input).is_err() {
            tracing::error!("message worker stopped");
        }
    }

    fn receive(&mut self, output: Output, cx: &mut Context<Self>) {
        match output {
            Output::Thread {
                chat,
                items,
                fetch,
                posters,
                pinned,
                older,
            } => {
                let mut shown = false;
                for thread in self.threads_of(&chat) {
                    thread.items = Arc::clone(&items);
                    thread.pinned = Arc::clone(&pinned);
                    thread.older = older;
                    thread.settle_going_back();
                    shown = true;
                }
                if shown {
                    let taken = self.prefs.auto_download;
                    for fetch in fetch.into_iter().filter(|fetch| taken.takes(fetch.kind)) {
                        self.fetch(fetch, Then::Keep, cx);
                    }
                    for job in posters {
                        self.make_poster(job, cx);
                    }
                    cx.notify();
                }
            }
            Output::Resend {
                chat,
                before,
                count,
            } => {
                tracing::info!(
                    chat = chat.as_str(),
                    count,
                    "asking the phone for a chat's messages"
                );
                let asking = self
                    .protocol
                    .read(cx)
                    .resend_history(&chat, &before, count, cx);
                cx.spawn(async move |log, cx| {
                    if let Err(error) = asking.await {
                        tracing::warn!(%error, "could not ask for the chat's history again");
                        let _ = log.update(cx, |log, cx| log.phone_refused(&chat, cx));
                    }
                })
                .detach();
            }
            Output::Unread { chat, messages } => {
                let marking = self.protocol.read(cx).mark_read(&chat, messages, cx);
                cx.background_spawn(async move {
                    if let Err(error) = marking.await {
                        tracing::warn!(%error, "could not mark messages as read");
                    }
                })
                .detach();
            }
        }
    }
}

impl MessageLog {
    /// The folder the maps of shared places are kept in.
    pub(crate) fn maps_dir(&self) -> &Arc<Path> {
        &self.maps_dir
    }
}
