//! Groups and communities: the communities the account belongs to and the
//! groups in each, opened or joined from the Communities place.
//!
//! [`CommunityBook`] keeps them in `communities.db` and asks the protocol
//! again on each connection; [`CommunitiesPane`] lists them in place of
//! the chat list.

mod book;
mod i18n;
mod pane;
mod store;

pub use book::CommunityBook;
pub use i18n::PT_BR;
pub use pane::{CommunitiesPane, CommunityGroupOpened};
