//! People and businesses: the profile panel that opens from a
//! conversation's header, and your own profile.
//!
//! [`ProfilePanel`] shows a chat's full-size picture, name, number and about
//! line, a business's public details and the groups in common
//! ([`GroupsInCommon`]), fetched when it opens; a group's runs the group
//! for an admin.
//! [`OwnProfile`] shows yours and changes your name, about and picture.

mod business_view;
mod encryption;
mod group_admin;
mod groups_in_common;
mod hours;
mod i18n;
mod members;
mod own;
mod panel;
mod sections;
mod upcoming;

pub use group_admin::{MembersAddRequested, OwnTagSet};
pub use groups_in_common::GroupsInCommon;
pub use i18n::PT_BR;
pub use members::PersonOpened;
pub use own::{OwnProfile, OwnProfileClosed};
pub use panel::{ChatWanted, ProfileClosed, ProfilePanel};
pub use sections::{
    ChatSettings, ChatSummary, DisappearingChosen, MediaRequested, MuteToggled, StarredRequested,
    Tile, TileOpened,
};
pub use upcoming::Upcoming;
