//! Conversations: every message natizap has seen, the open chat's messages
//! and sending new ones.
//!
//! [`MessageLog`] stores history and live messages and keeps the open chat
//! current; [`ConversationView`] renders it with a composer and plays voice
//! notes inside their bubbles.

mod authors;
mod bubble;
mod call_bubble;
mod carousel;
mod day;
mod export;
mod extra_view;
mod first_page;
mod gifs;
mod i18n;
mod items;
mod keys;
mod library;
mod log;
mod map;
mod media;
mod media_browser;
mod media_view;
mod message;
mod overview;
mod poll;
mod poll_composer;
mod poll_view;
mod presence;
mod preview;
mod quote;
mod rich_text;
mod round_video;
mod search_view;
mod selection;
mod send_preview;
mod settings_view;
mod store;
mod summary;
mod sync;
#[cfg(test)]
mod testing;
mod text_pill;
mod text_search;
mod thumbs;
mod view;
mod voice;
mod voice_view;
mod zoom;

pub use i18n::PT_BR;
pub use keys::{FindInChat, hotkeys};
pub use log::{
    FileNotSent, ForwardRequested, MessageLog, MessageRecord, MessageSent, OpenChat, Pane,
    ReminderDue, StoredStatus, TypingLook,
};
pub use overview::{ChatOverview, MediaTile, TileImage};
pub use search_view::{MessageSearch, SearchHitOpened};
pub use settings_view::ChatSettings;
pub use view::{
    CallRequested, ChatClosed, ChatRequested, ContactsRequested, ConversationView, DraftsChanged,
    DraggedPane, MaximizeToggled, MuteRequested, PlanDismissed, PlanOffer, PlanTaken,
    PlayRequested, ProfileRequested, StickerEditWanted, StickerFavoriteToggled,
    StickerOfPhotoWanted, StickerPackWanted, Tiling,
};
