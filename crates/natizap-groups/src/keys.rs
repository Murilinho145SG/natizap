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

/// The groups' shortcuts, for the app to bind and list.
#[must_use]
pub fn hotkeys() -> Vec<Hotkey> {
    vec![Hotkey::new(
        Shortcut::new("secondary-shift-n"),
        "New group",
        NewGroup,
    )]
}
