//! How a keyboard shortcut's keys read on screen.

/// A shortcut's keys, as GPUI binds them (`secondary-shift-m`):
/// `secondary` is Cmd on macOS and Ctrl elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut(&'static str);

impl Shortcut {
    /// The shortcut bound to `keys`, in GPUI's notation.
    #[must_use]
    pub const fn new(keys: &'static str) -> Self {
        Self(keys)
    }

    /// The keys in GPUI's notation, to bind them.
    #[must_use]
    pub const fn keys(self) -> &'static str {
        self.0
    }

    /// The keys as a tooltip spells them: `Ctrl+Shift+M`, or `⌘⇧M` on a
    /// Mac.
    #[must_use]
    pub fn label(self) -> String {
        let mac = cfg!(target_os = "macos");
        self.parts().join(if mac { "" } else { "+" })
    }

    /// Each key on its own, as keycaps show them: `Ctrl`, `Shift`, `M`.
    #[must_use]
    pub fn parts(self) -> Vec<String> {
        let mac = cfg!(target_os = "macos");
        self.0
            .split('-')
            .map(|part| match (part, mac) {
                ("secondary", true) => "⌘".to_owned(),
                ("secondary" | "ctrl", false) => "Ctrl".to_owned(),
                ("ctrl", true) => "⌃".to_owned(),
                ("shift", true) => "⇧".to_owned(),
                ("shift", false) => "Shift".to_owned(),
                ("alt", true) => "⌥".to_owned(),
                ("alt", false) => "Alt".to_owned(),
                ("up", _) => "↑".to_owned(),
                ("down", _) => "↓".to_owned(),
                ("left", _) => "←".to_owned(),
                ("right", _) => "→".to_owned(),
                ("pageup", _) => "Page Up".to_owned(),
                ("pagedown", _) => "Page Down".to_owned(),
                (key, _) => named(key),
            })
            .collect()
    }

    /// `tip`, with the keys that do the same after it.
    #[must_use]
    pub fn tip(self, tip: &str) -> String {
        format!("{tip} ({})", self.label())
    }
}

/// A key as its keycap reads: a letter in capitals, a named key such as
/// `tab` or `escape` with only its first letter so.
fn named(key: &str) -> String {
    let mut letters = key.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::Shortcut;

    #[test]
    fn tooltips_spell_the_keys_for_the_system() {
        let mute = Shortcut::new("secondary-shift-m");
        let next = Shortcut::new("alt-down");
        if cfg!(target_os = "macos") {
            assert_eq!(mute.label(), "⌘⇧M");
            assert_eq!(next.label(), "⌥↓");
        } else {
            assert_eq!(mute.label(), "Ctrl+Shift+M");
            assert_eq!(next.label(), "Alt+↓");
            assert_eq!(mute.tip("Mute"), "Mute (Ctrl+Shift+M)");
        }
    }

    #[test]
    fn named_keys_read_as_words() {
        let ctrl = if cfg!(target_os = "macos") {
            "⌃"
        } else {
            "Ctrl"
        };
        assert_eq!(Shortcut::new("ctrl-tab").parts(), [ctrl, "Tab"]);
        assert_eq!(Shortcut::new("ctrl-pagedown").parts(), [ctrl, "Page Down"]);
        assert_eq!(Shortcut::new("escape").parts(), ["Escape"]);
    }
}
