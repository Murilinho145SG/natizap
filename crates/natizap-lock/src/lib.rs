//! The app lock: a password natizap asks for when it opens and after the
//! window has been away a while, which also guards the locked chats.
//!
//! [`AppLock`] keeps the password, as a slow hash in `lock.conf`, and
//! whether natizap is locked; [`LockScreen`] asks for the password, over
//! the window or in a dialog; [`LockSettings`] is the settings page that
//! turns it on and off.

mod field;
mod i18n;
mod keeper;
mod keys;
mod screen;
mod settings;

pub use i18n::PT_BR;
pub use keeper::{AppLock, LockAfter, SHORTEST_PASSWORD};
pub use keys::{LockNow, hotkeys};
pub use screen::{Guarding, LockScreen, UnlockDismissed, Unlocked};
pub use settings::LockSettings;
