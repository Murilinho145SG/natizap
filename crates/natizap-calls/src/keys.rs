//! The call's controls on the keyboard, wherever natizap has focus: the
//! keys meeting apps use, so hands that know them need not learn new ones.

use std::rc::Rc;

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
        HangUp,
        /// Turns live captions on or off.
        ToggleCaptions
    ]
);

pub(crate) const MUTE: Shortcut = Shortcut::new("secondary-shift-m");
pub(crate) const CAMERA: Shortcut = Shortcut::new("secondary-shift-o");
pub(crate) const HANG_UP: Shortcut = Shortcut::new("secondary-shift-h");
pub(crate) const CAPTIONS: Shortcut = Shortcut::new("secondary-shift-l");

/// The call controls' shortcuts, for the app to bind and list.
#[must_use]
pub fn hotkeys() -> Vec<Hotkey> {
    vec![
        Hotkey::new(MUTE, "Mute or unmute", ToggleMute),
        Hotkey::new(CAMERA, "Turn the camera on or off", ToggleCamera),
        Hotkey::new(HANG_UP, "Hang up", HangUp),
        Hotkey::new(CAPTIONS, "Turn captions on or off", ToggleCaptions),
    ]
}

impl CallDesk {
    /// Answers the call controls' keys in every window, for whichever of
    /// the desks `desks` gives has a call under way: each account has a
    /// desk, and GPUI hands an app-wide action to one listener only.
    pub fn answer_keys(desks: impl Fn(&App) -> Vec<Entity<Self>> + 'static, cx: &mut App) {
        let desks = Rc::new(desks);
        let busy = move |cx: &App| {
            desks(cx)
                .into_iter()
                .find(|desk| desk.read(cx).call(cx).is_some())
        };
        let muting = busy.clone();
        cx.on_action(move |_: &ToggleMute, cx| {
            if let Some(desk) = muting(cx) {
                desk.update(cx, Self::toggle_muted);
            }
        });
        let filming = busy.clone();
        cx.on_action(move |_: &ToggleCamera, cx| {
            if let Some(desk) = filming(cx) {
                desk.update(cx, Self::toggle_camera);
            }
        });
        let captioning = busy.clone();
        cx.on_action(move |_: &ToggleCaptions, cx| {
            if let Some(desk) = captioning(cx)
                && desk.read(cx).captions_possible()
            {
                desk.update(cx, Self::toggle_captions);
            }
        });
        cx.on_action(move |_: &HangUp, cx| {
            if let Some(desk) = busy(cx) {
                desk.update(cx, Self::hang_up);
            }
        });
    }
}
