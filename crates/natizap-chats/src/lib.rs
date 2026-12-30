//! The chat list: every conversation, ordered like on the phone, with unread
//! counts, pins, mutes and the archive.
//!
//! [`ChatList`] keeps the chats in sync with WhatsApp and cached on disk;
//! [`ChatListView`] renders them.

mod actions;
mod book;
mod filters;
mod i18n;
mod keys;
mod list;
mod lists;
mod picker;
mod store;
mod switcher;
mod sync;
mod typing;
mod view;

pub use i18n::PT_BR;
pub use keys::{GO_TO_CHAT, NEW_CHAT, hotkeys};
pub use list::{ChatList, ChatRow};
pub use picker::{ChatPicker, ChatsPicked, PickerDismissed};
pub use switcher::{ChatSwitcher, NewChat, PersonChosen, SwitchChat};
pub use view::{
    ChatAt, ChatForgotten, ChatListView, ChatOpenedBeside, ChatOpenedInTab, ChatSelected, ChatStep,
    DraggedChat, EarlierRequested, InfoRequested, LetThroughToggled, LockWanted,
    LockedChatsRequested, NextChat, NextUnreadChat, PreviousChat, QueryChanged, StatusRequested,
};
