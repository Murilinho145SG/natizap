//! Channels: the ones the account follows, read as a feed of posts, reacted
//! to, followed by their link, muted and left.
//!
//! [`ChannelBook`] keeps the channels in `channels.db` and fetches their
//! posts through the protocol; [`ChannelsPane`] lists them in place of the
//! chat list and [`ChannelFeed`] shows the open one's posts.

mod book;
mod feed;
mod files;
mod i18n;
mod page;
mod pane;
mod store;

pub use book::ChannelBook;
pub use feed::{ChannelFeed, ChannelPlayRequested, PhoneRequested, PostForwardRequested};
pub use i18n::PT_BR;
pub use pane::ChannelsPane;
