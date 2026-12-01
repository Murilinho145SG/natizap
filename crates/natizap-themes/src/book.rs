//! Which theme natizap draws with, the ones it comes with and the ones the
//! user made, and the language its interface speaks, kept across runs.

use std::path::{Path, PathBuf};

use gpui::{AppContext as _, Context, EventEmitter, SharedString};
use natizap_ui::Language;
use natizap_ui::theme::{GRAPHITE, NATIVE, Theme};

use crate::file::ThemeFile;

/// A theme the user can choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub name: SharedString,
    pub theme: Theme,
    /// The user made it, so it can be changed and deleted.
    pub custom: bool,
}

/// The user chose a theme, or changed the one in use: what natizap shows
/// outside its window, such as its icon, follows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeChosen(pub Theme);

/// The user chose the language the interface speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageChosen(pub Language);

/// Every theme, and the one in use, applied as the app's theme.
#[derive(Debug)]
pub struct ThemeBook {
    /// The themes the user made, by name, sorted.
    custom: Vec<(SharedString, ThemeFile)>,
    chosen: SharedString,
    /// The language the interface speaks.
    language: Language,
    /// Where the choices are kept.
    chosen_path: PathBuf,
    /// Where the user's themes are kept, one file each.
    dir: PathBuf,
}

impl EventEmitter<ThemeChosen> for ThemeBook {}
impl EventEmitter<LanguageChosen> for ThemeBook {}

impl ThemeBook {
    /// Reads the themes kept in `data_dir` and draws with the chosen one.
    pub fn new(data_dir: &Path, cx: &mut Context<Self>) -> Self {
        let dir = data_dir.join("themes");
        let chosen_path = data_dir.join("themes.conf");
        let custom = read_custom(&dir);
        let kept = std::fs::read_to_string(&chosen_path).unwrap_or_default();
        let value = |wanted: &str| {
            kept.lines()
                .filter_map(|line| line.split_once('='))
                .find(|(key, _)| key.trim() == wanted)
                .map(|(_, value)| value.trim().to_owned())
        };
        let chosen = value("theme").map_or_else(|| "Graphite".into(), SharedString::from);
        // Until the user picks one, the system's, when natizap speaks it.
        let language = value("language")
            .and_then(|code| Language::from_code(&code))
            .unwrap_or_else(Language::system);
        let book = Self {
            custom,
            chosen,
            language,
            chosen_path,
            dir,
        };
        cx.set_global(book.theme());
        book
    }

    /// Every theme, the native ones first.
    #[must_use]
    pub fn choices(&self) -> Vec<Choice> {
        NATIVE
            .iter()
            .map(|(name, theme)| Choice {
                name: (*name).into(),
                theme: *theme,
                custom: false,
            })
            .chain(self.custom.iter().map(|(name, file)| Choice {
                name: name.clone(),
                theme: file.theme,
                custom: true,
            }))
            .collect()
    }

    /// The theme in use, by name.
    #[must_use]
    pub fn chosen(&self) -> &SharedString {
        &self.chosen
    }

    /// The theme in use, never a preview.
    #[must_use]
    pub fn theme(&self) -> Theme {
        self.theme_of(&self.chosen).unwrap_or(GRAPHITE)
    }

    /// The native theme a user's theme starts from, or the theme itself
    /// when native.
    pub(crate) fn base_of(&self, name: &str) -> SharedString {
        self.custom
            .iter()
            .find(|(custom, _)| custom == name)
            .map_or_else(
                || name.to_owned().into(),
                |(_, file)| file.base.clone().into(),
            )
    }

    fn theme_of(&self, name: &str) -> Option<Theme> {
        self.choices()
            .into_iter()
            .find(|choice| choice.name == name)
            .map(|choice| choice.theme)
    }

    /// Draws with the theme called `name` from now on, and keeps the choice.
    pub fn choose(&mut self, name: &SharedString, cx: &mut Context<Self>) {
        let Some(theme) = self.theme_of(name) else {
            return;
        };
        self.chosen = name.clone();
        Self::apply(theme, cx);
        cx.emit(ThemeChosen(theme));
        self.keep(cx);
        cx.notify();
    }

    /// The language the interface speaks.
    #[must_use]
    pub fn language(&self) -> Language {
        self.language
    }

    /// Speaks `language` from now on, and keeps the choice.
    pub fn choose_language(&mut self, language: Language, cx: &mut Context<Self>) {
        self.language = language;
        cx.emit(LanguageChosen(language));
        self.keep(cx);
        cx.notify();
    }

    /// Writes the choices down.
    fn keep(&self, cx: &mut Context<Self>) {
        let text = format!("theme={}\nlanguage={}\n", self.chosen, self.language.code());
        let path = self.chosen_path.clone();
        cx.background_spawn(async move {
            if let Err(error) = std::fs::write(&path, text) {
                tracing::warn!(%error, "could not keep the theme and language chosen");
            }
        })
        .detach();
    }

    /// Draws with `theme` for now, without choosing it: the editor's live
    /// preview.
    pub(crate) fn preview(theme: Theme, cx: &mut Context<Self>) {
        Self::apply(theme, cx);
    }

    /// Draws with the chosen theme again, after a preview.
    pub(crate) fn restore(&self, cx: &mut Context<Self>) {
        Self::apply(self.theme(), cx);
    }

    /// Keeps `theme`, starting from the native `base`, as the user's theme
    /// called `name`, and draws with it.
    pub(crate) fn save(&mut self, name: &str, base: &str, theme: Theme, cx: &mut Context<Self>) {
        let name: SharedString = clean_name(name).into();
        let file = ThemeFile {
            base: base.to_owned(),
            theme,
        };
        let (path, text) = (self.dir.join(format!("{name}.theme")), file.format());
        let dir = self.dir.clone();
        cx.background_spawn(async move {
            let written = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, text));
            if let Err(error) = written {
                tracing::warn!(%error, "could not keep a theme");
            }
        })
        .detach();
        self.custom.retain(|(custom, _)| *custom != name);
        self.custom.push((name.clone(), file));
        self.custom.sort_by(|a, b| a.0.cmp(&b.0));
        self.choose(&name, cx);
    }

    /// Deletes the user's theme called `name`; Graphite takes its place if
    /// it was in use.
    pub(crate) fn delete(&mut self, name: &SharedString, cx: &mut Context<Self>) {
        self.custom.retain(|(custom, _)| custom != name);
        let path = self.dir.join(format!("{name}.theme"));
        cx.background_spawn(async move {
            if let Err(error) = std::fs::remove_file(&path) {
                tracing::warn!(%error, "could not delete a theme");
            }
        })
        .detach();
        if self.chosen == *name {
            self.choose(&"Graphite".into(), cx);
        }
        cx.notify();
    }

    fn apply(theme: Theme, cx: &mut Context<Self>) {
        cx.set_global(theme);
        cx.refresh_windows();
    }
}

/// The user's themes in `dir`, by name, sorted.
fn read_custom(dir: &Path) -> Vec<(SharedString, ThemeFile)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut custom: Vec<(SharedString, ThemeFile)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "theme")
        })
        .filter_map(|path| {
            let name = path.file_stem()?.to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).ok()?;
            Some((name.into(), ThemeFile::parse(&text)))
        })
        .collect();
    custom.sort_by(|a, b| a.0.cmp(&b.0));
    custom
}

/// `name` fit for a file name: letters, digits, spaces, dashes and
/// underscores, never a native theme's name.
fn clean_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect::<String>()
        .trim()
        .to_owned();
    let cleaned = if cleaned.is_empty() {
        "My theme".to_owned()
    } else {
        cleaned
    };
    if NATIVE.iter().any(|(native, _)| *native == cleaned) {
        format!("{cleaned} copy")
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_fit_for_files_and_never_native() {
        assert_eq!(clean_name("Sun/set ✨"), "Sunset");
        assert_eq!(clean_name("  "), "My theme");
        assert_eq!(clean_name("Midnight"), "Midnight copy");
    }
}
