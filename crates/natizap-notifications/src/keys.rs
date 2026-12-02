//! Do Not Disturb's keyboard shortcut.

use gpui::actions;
use natizap_ui::{Hotkey, Shortcut};

actions!(
    natizap_notifications,
    [
        /// Turns Do Not Disturb on until turned off, or off.
        ToggleDoNotDisturb
    ]
);

/// The notifications' shortcuts, for the app to bind and list.
#[must_use]
pub fn hotkeys() -> Vec<Hotkey> {
    vec![Hotkey::new(
        Shortcut::new("secondary-alt-d"),
        "Do not disturb",
        ToggleDoNotDisturb,
    )]
}
