//! The groups' keyboard shortcut.

use gpui::actions;
use natizap_ui::{Hotkey, Shortcut};

actions!(
    natizap_groups,
    [
        /// Starts making a group: the app asks who to put in it.
        NewGroup
    ]
);

/// Starts making a group.
pub const NEW_GROUP: Shortcut = Shortcut::new("secondary-shift-n");

/// The groups' shortcuts, for the app to bind and list.
#[must_use]
pub fn hotkeys() -> Vec<Hotkey> {
    vec![Hotkey::new(NEW_GROUP, "New group", NewGroup)]
}
