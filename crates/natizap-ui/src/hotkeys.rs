//! The keyboard shortcuts every feature hands the app: one table that both
//! binds the keys and lists them for people to learn.

use gpui::{Action, App, KeyBinding};

use crate::Shortcut;

/// One shortcut: its keys, what it does, in a few words, and the action
/// it fires.
#[derive(Debug)]
pub struct Hotkey {
    shortcut: Shortcut,
    what: &'static str,
    action: Box<dyn Action>,
    listed: bool,
}

impl Hotkey {
    /// `shortcut` fires `action`, which does `what`.
    pub fn new(shortcut: Shortcut, what: &'static str, action: impl Action) -> Self {
        Self {
            shortcut,
            what,
            action: Box::new(action),
            listed: true,
        }
    }

    /// Bound, but left out of the list: one of a run another shortcut
    /// already stands for, as `Ctrl+1` does for `Ctrl+2` to `Ctrl+9`.
    #[must_use]
    pub fn unlisted(mut self) -> Self {
        self.listed = false;
        self
    }

    /// The shortcut's keys.
    #[must_use]
    pub fn shortcut(&self) -> Shortcut {
        self.shortcut
    }

    /// What the shortcut does.
    #[must_use]
    pub fn what(&self) -> &'static str {
        self.what
    }

    /// The action the shortcut fires.
    #[must_use]
    pub fn action(&self) -> &dyn Action {
        self.action.as_ref()
    }
}

/// A feature's shortcuts under one heading.
#[derive(Debug)]
pub struct HotkeyGroup {
    title: &'static str,
    hotkeys: Vec<Hotkey>,
}

impl HotkeyGroup {
    /// `hotkeys`, listed under `title`.
    #[must_use]
    pub fn new(title: &'static str, hotkeys: Vec<Hotkey>) -> Self {
        Self { title, hotkeys }
    }

    /// The heading.
    #[must_use]
    pub fn title(&self) -> &'static str {
        self.title
    }

    /// The shortcuts people are shown, in order.
    pub fn listed(&self) -> impl Iterator<Item = &Hotkey> {
        self.hotkeys.iter().filter(|hotkey| hotkey.listed)
    }
}

/// Binds every shortcut in `groups`, in every window. Keys GPUI cannot
/// parse are logged and skipped.
pub fn bind_hotkeys(groups: &[HotkeyGroup], cx: &mut App) {
    let bindings: Vec<KeyBinding> = groups
        .iter()
        .flat_map(|group| &group.hotkeys)
        .filter_map(|hotkey| {
            let keys = hotkey.shortcut.keys();
            // `secondary` only resolves through `load`: `KeyBinding::new`
            // panics on it.
            KeyBinding::load(keys, hotkey.action.boxed_clone(), None, false, None, cx)
                .inspect_err(|error| tracing::error!(%error, keys, "invalid key binding"))
                .ok()
        })
        .collect();
    cx.bind_keys(bindings);
}
