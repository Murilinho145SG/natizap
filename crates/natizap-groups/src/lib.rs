//! Groups and communities: the communities the account belongs to and the
//! groups in each, opened or joined from the Communities place, and making
//! new groups.
//!
//! [`CommunityBook`] keeps them in `communities.db` and asks the protocol
//! again on each connection; [`CommunitiesPane`] lists them in place of
//! the chat list. [`NewGroupForm`] names and makes a new group of people
//! already chosen.

mod book;
mod i18n;
mod keys;
mod new_group;
mod pane;
mod store;

pub use book::CommunityBook;
pub use i18n::PT_BR;
pub use keys::{NEW_GROUP, NewGroup, hotkeys};
pub use new_group::{GroupCreated, NewGroupDismissed, NewGroupForm};
pub use pane::{CommunitiesPane, CommunityGroupOpened};
