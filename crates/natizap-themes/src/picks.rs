//! Which theme is in use: the one chosen, or, following the system, the
//! one chosen for light or for dark.

use gpui::SharedString;

/// What natizap draws with until the user chooses, and in place of a
/// theme deleted.
const DARK: &str = "Graphite";
const LIGHT: &str = "Light";

/// The themes the user picked, by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picks {
    chosen: SharedString,
    /// The last light theme chosen, and the last dark one.
    light: SharedString,
    dark: SharedString,
    /// Whether the system says which of the two is in use.
    follow: bool,
    /// Whether the system was last seen light.
    system_light: bool,
}

impl Default for Picks {
    fn default() -> Self {
        Self {
            chosen: DARK.into(),
            light: LIGHT.into(),
            dark: DARK.into(),
            follow: false,
            system_light: false,
        }
    }
}

impl Picks {
    /// Reads them back from `value`, which gives what `themes.conf` keeps
    /// under a key. `is_light` says whether a theme there is one of light,
    /// `None` for one that is gone.
    pub(crate) fn kept(
        value: impl Fn(&str) -> Option<String>,
        is_light: impl Fn(&str) -> Option<bool>,
    ) -> Self {
        let mut picks = Self::default();
        let theme = |key: &str| value(key).and_then(|name| Some((is_light(&name)?, name)));
        // The one in use tells the light or dark one when a version before
        // these were kept wrote the file.
        for key in ["theme", "light", "dark"] {
            if let Some((light, name)) = theme(key) {
                if key == "theme" {
                    picks.chosen = name.clone().into();
                }
                picks.fill(name.into(), light);
            }
        }
        let on = |key: &str| value(key).is_some_and(|kept| kept == "true");
        picks.follow = on("follow_system");
        picks.system_light = on("system_light");
        picks
    }

    /// Their lines in `themes.conf`.
    pub(crate) fn format(&self) -> String {
        format!(
            "theme={}\nlight={}\ndark={}\nfollow_system={}\nsystem_light={}\n",
            self.chosen, self.light, self.dark, self.follow, self.system_light
        )
    }

    /// The theme in use.
    pub(crate) fn in_use(&self) -> &SharedString {
        match (self.follow, self.system_light) {
            (false, _) => &self.chosen,
            (true, true) => &self.light,
            (true, false) => &self.dark,
        }
    }

    /// The theme for light, or for dark.
    pub(crate) fn preferred(&self, light: bool) -> &SharedString {
        if light { &self.light } else { &self.dark }
    }

    pub(crate) fn follows(&self) -> bool {
        self.follow
    }

    /// Follows the system, or stays with the theme in use.
    pub(crate) fn set_follow(&mut self, follow: bool) {
        self.chosen = self.in_use().clone();
        self.follow = follow;
    }

    /// The system turned light, or dark. Returns whether that is news.
    pub(crate) fn set_system_light(&mut self, light: bool) -> bool {
        std::mem::replace(&mut self.system_light, light) != light
    }

    /// Picks the theme `name`, one of light or not: the one in use, or,
    /// following the system, the one for that.
    pub(crate) fn choose(&mut self, name: SharedString, light: bool) {
        if !self.follow {
            self.chosen = name.clone();
        }
        self.fill(name, light);
    }

    /// Puts natizap's own themes where the deleted theme `name` was.
    pub(crate) fn forget(&mut self, name: &SharedString) {
        for (pick, own) in [
            (&mut self.chosen, DARK),
            (&mut self.light, LIGHT),
            (&mut self.dark, DARK),
        ] {
            if pick == name {
                *pick = own.into();
            }
        }
    }

    fn fill(&mut self, name: SharedString, light: bool) {
        if light {
            self.light = name;
        } else {
            self.dark = name;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Picks;

    /// The picks a file with `text` keeps, "Nuvem" and "Light" being the
    /// light themes and "Gone" deleted.
    fn read(text: &str) -> Picks {
        Picks::kept(
            |wanted| {
                text.lines()
                    .filter_map(|line| line.split_once('='))
                    .find(|(key, _)| *key == wanted)
                    .map(|(_, value)| value.to_owned())
            },
            |name| (name != "Gone").then_some(name == "Nuvem" || name == "Light"),
        )
    }

    #[test]
    fn follows_the_system_between_the_two_themes_chosen() {
        let mut picks = read("theme=Nord\n");
        picks.choose("Nuvem".into(), true);
        assert_eq!(picks.in_use(), "Nuvem");
        picks.set_follow(true);
        assert_eq!(picks.in_use(), "Nord");
        assert!(picks.set_system_light(true));
        assert!(!picks.set_system_light(true));
        assert_eq!(picks.in_use(), "Nuvem");
        // A dark theme picked in the light waits for the dark.
        picks.choose("OLED".into(), false);
        assert_eq!(picks.in_use(), "Nuvem");
        picks.set_system_light(false);
        assert_eq!(picks.in_use(), "OLED");
        assert_eq!(read(&picks.format()), picks);
        // Following no more, nothing changes on screen.
        picks.set_follow(false);
        assert_eq!(picks.in_use(), "OLED");
    }

    #[test]
    fn a_theme_that_is_gone_gives_its_place_to_natizaps_own() {
        assert_eq!(read("theme=Gone\nlight=Gone\n"), Picks::default());
        let mut picks = read("theme=Nuvem\nfollow_system=true\nsystem_light=true\n");
        picks.forget(&"Nuvem".into());
        assert_eq!(picks.in_use(), "Light");
    }
}
