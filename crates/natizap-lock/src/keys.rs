//! The lock's keyboard shortcut.

use gpui::actions;
use natizap_ui::{Hotkey, Shortcut};

actions!(
    natizap_lock,
    [
        /// Locks natizap at once.
        LockNow
    ]
);

/// The lock's shortcuts, for the app to bind and list.
#[must_use]
pub fn hotkeys() -> Vec<Hotkey> {
    vec![Hotkey::new(
        Shortcut::new("secondary-alt-l"),
        "Lock natizap",
        LockNow,
    )]
}
