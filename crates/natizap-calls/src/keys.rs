//! The call's controls on the keyboard, wherever natizap has focus: the
//! keys meeting apps use, so hands that know them need not learn new ones.

use gpui::{App, Entity, actions};
use natizap_ui::{Hotkey, Shortcut};

use crate::desk::CallDesk;

actions!(
    call,
    [
        /// Silences the microphone, or lets it be heard again.
        ToggleMute,
        /// Turns the camera on or off.
        ToggleCamera,
        /// Ends the call under way.
        HangUp
    ]
);

pub(crate) const MUTE: Shortcut = Shortcut::new("secondary-shift-m");
pub(crate) const CAMERA: Shortcut = Shortcut::new("secondary-shift-o");
pub(crate) const HANG_UP: Shortcut = Shortcut::new("secondary-shift-h");

/// The call controls' shortcuts, for the app to bind and list.
#[must_use]
pub fn hotkeys() -> Vec<Hotkey> {
    vec![
        Hotkey::new(MUTE, "Mute or unmute", ToggleMute),
        Hotkey::new(CAMERA, "Turn the camera on or off", ToggleCamera),
        Hotkey::new(HANG_UP, "Hang up", HangUp),
    ]
}

impl CallDesk {
    /// Answers the call controls' keys in every window, for `desk`.
    pub fn answer_keys(desk: &Entity<Self>, cx: &mut App) {
        let muting = desk.clone();
        cx.on_action(move |_: &ToggleMute, cx| muting.update(cx, Self::toggle_muted));
        let filming = desk.clone();
        cx.on_action(move |_: &ToggleCamera, cx| filming.update(cx, Self::toggle_camera));
        let ending = desk.clone();
        cx.on_action(move |_: &HangUp, cx| ending.update(cx, Self::hang_up));
    }
}
