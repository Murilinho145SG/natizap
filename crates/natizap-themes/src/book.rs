//! Which theme natizap draws with, the ones it comes with and the ones the
//! user made, and the language its interface speaks, kept across runs.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{AppContext as _, Context, EventEmitter, SharedString, Task, WindowAppearance};
use natizap_ui::Language;
use natizap_ui::theme::{CornerStyle, GRAPHITE, Glass, NATIVE, Theme};

use crate::file::ThemeFile;
use crate::picks::Picks;

/// How long the system's light or dark is left to settle: as natizap
/// starts it says light until it knows better.
const SETTLING: Duration = Duration::from_millis(300);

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

/// How thick the glass is, when it is see-through at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Thickness {
    Thin,
    Regular,
    Thick,
}

impl Thickness {
    /// Every thickness, thinnest first.
    pub(crate) const ALL: [Self; 3] = [Self::Thin, Self::Regular, Self::Thick];

    /// How `themes.conf` keeps it.
    fn key(self) -> &'static str {
        match self {
            Self::Thin => "thin",
            Self::Regular => "regular",
            Self::Thick => "thick",
        }
    }

    /// The thickness `themes.conf` keeps as `key`.
    fn kept(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|thickness| thickness.key() == key)
    }

    /// How the settings name it.
    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Thin => "Thin",
            Self::Regular => "Regular",
            Self::Thick => "Thick",
        }
    }

    fn glass(self) -> Glass {
        match self {
            Self::Thin => Glass::Thin,
            Self::Regular => Glass::Regular,
            Self::Thick => Glass::Thick,
        }
    }
}

/// How `themes.conf` keeps a corner style.
fn corners_key(corners: CornerStyle) -> &'static str {
    match corners {
        CornerStyle::Round => "round",
        CornerStyle::Soft => "soft",
        CornerStyle::Square => "square",
    }
}

/// The corner style `themes.conf` keeps as `key`.
fn kept_corners(key: &str) -> Option<CornerStyle> {
    CornerStyle::ALL
        .into_iter()
        .find(|corners| corners_key(*corners) == key)
}

/// Every theme, and the one in use, applied as the app's theme.
#[derive(Debug)]
pub struct ThemeBook {
    /// The themes the user made, by name, sorted.
    custom: Vec<(SharedString, ThemeFile)>,
    picks: Picks,
    /// Waiting for the system's light or dark to settle.
    settling: Option<Task<()>>,
    /// The language the interface speaks.
    language: Language,
    /// How thick the glass is.
    thickness: Thickness,
    /// Glass drawn opaque, whatever its thickness.
    opaque: bool,
    /// How rounded the interface is.
    corners: CornerStyle,
    /// Things change at once instead of moving.
    still: bool,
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
        let picks = Picks::kept(value, |name| {
            theme_among(&custom, name).map(|theme| theme.is_light())
        });
        // Until the user picks one, the system's, when natizap speaks it.
        let language = value("language")
            .and_then(|code| Language::from_code(&code))
            .unwrap_or_else(Language::system);
        let thickness = value("glass")
            .and_then(|kept| Thickness::kept(&kept))
            .unwrap_or(Thickness::Regular);
        let book = Self {
            custom,
            picks,
            settling: None,
            language,
            thickness,
            corners: value("corners")
                .and_then(|kept| kept_corners(&kept))
                .unwrap_or(CornerStyle::Round),
            opaque: value("opaque").is_some_and(|kept| kept == "true"),
            still: value("still").is_some_and(|kept| kept == "true"),
            chosen_path,
            dir,
        };
        cx.set_global(book.theme());
        cx.set_reduce_motion(book.still);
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
        self.picks.in_use()
    }

    /// The theme in use, never a preview.
    #[must_use]
    pub fn theme(&self) -> Theme {
        self.dressed(self.theme_of(self.chosen()).unwrap_or(GRAPHITE))
    }

    /// `theme` with the glass and the corners the user chose.
    fn dressed(&self, theme: Theme) -> Theme {
        Theme {
            glass: if self.opaque {
                Glass::Solid
            } else {
                self.thickness.glass()
            },
            corners: self.corners,
            ..theme
        }
    }

    /// How thick the glass is.
    #[must_use]
    pub(crate) fn thickness(&self) -> Thickness {
        self.thickness
    }

    /// Whether glass is drawn opaque.
    #[must_use]
    pub(crate) fn opaque(&self) -> bool {
        self.opaque
    }

    /// How rounded the interface is.
    #[must_use]
    pub(crate) fn corners(&self) -> CornerStyle {
        self.corners
    }

    /// Rounds the interface as `corners` from now on, and keeps the choice.
    pub(crate) fn set_corners(&mut self, corners: CornerStyle, cx: &mut Context<Self>) {
        self.corners = corners;
        self.look_changed(cx);
    }

    /// Whether things change at once instead of moving.
    #[must_use]
    pub(crate) fn still(&self) -> bool {
        self.still
    }

    /// Draws the glass `thickness` thick, and see-through, from now on,
    /// and keeps the choice.
    pub(crate) fn set_thickness(&mut self, thickness: Thickness, cx: &mut Context<Self>) {
        self.thickness = thickness;
        self.opaque = false;
        self.look_changed(cx);
    }

    /// Draws the glass opaque, or see-through again, and keeps the choice.
    pub(crate) fn set_opaque(&mut self, opaque: bool, cx: &mut Context<Self>) {
        self.opaque = opaque;
        self.look_changed(cx);
    }

    /// Lets things change at once instead of moving, or move again, and
    /// keeps the choice.
    pub(crate) fn set_still(&mut self, still: bool, cx: &mut Context<Self>) {
        self.still = still;
        cx.set_reduce_motion(still);
        self.keep(cx);
        cx.notify();
    }

    fn look_changed(&mut self, cx: &mut Context<Self>) {
        Self::apply(self.theme(), cx);
        self.keep(cx);
        cx.notify();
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
        theme_among(&self.custom, name)
    }

    /// Draws with the theme called `name` from now on, and keeps the
    /// choice; following the system, once it is as light or as dark.
    pub fn choose(&mut self, name: &SharedString, cx: &mut Context<Self>) {
        let Some(theme) = self.theme_of(name) else {
            return;
        };
        self.picks.choose(name.clone(), theme.is_light());
        self.picks_changed(cx);
    }

    /// Whether the system's light or dark says which theme is in use.
    #[must_use]
    pub(crate) fn follows_system(&self) -> bool {
        self.picks.follows()
    }

    /// The theme in use while the system is light, or dark.
    #[must_use]
    pub(crate) fn preferred(&self, light: bool) -> &SharedString {
        self.picks.preferred(light)
    }

    /// Follows the system between the light and the dark theme chosen, or
    /// stays with the one in use, and keeps the choice.
    pub(crate) fn follow_system(&mut self, follow: bool, cx: &mut Context<Self>) {
        self.picks.set_system_light(system_light(cx));
        self.picks.set_follow(follow);
        self.picks_changed(cx);
    }

    /// The system may have turned light, or dark: whoever has a window
    /// says so, as the system tells only windows.
    pub fn system_changed(&mut self, cx: &mut Context<Self>) {
        self.settling = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLING).await;
            let _ = this.update(cx, |book, cx| {
                if book.picks.set_system_light(system_light(cx)) {
                    book.picks_changed(cx);
                }
            });
        }));
    }

    fn picks_changed(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme();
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
        let text = format!(
            "{}language={}\nglass={}\nopaque={}\ncorners={}\nstill={}\n",
            self.picks.format(),
            self.language.code(),
            self.thickness.key(),
            self.opaque,
            corners_key(self.corners),
            self.still,
        );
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
    pub(crate) fn preview(&self, theme: Theme, cx: &mut Context<Self>) {
        Self::apply(self.dressed(theme), cx);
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

    /// Deletes the user's theme called `name`; one of natizap's own takes
    /// its place if it was chosen.
    pub(crate) fn delete(&mut self, name: &SharedString, cx: &mut Context<Self>) {
        self.custom.retain(|(custom, _)| custom != name);
        let path = self.dir.join(format!("{name}.theme"));
        cx.background_spawn(async move {
            if let Err(error) = std::fs::remove_file(&path) {
                tracing::warn!(%error, "could not delete a theme");
            }
        })
        .detach();
        self.picks.forget(name);
        self.picks_changed(cx);
    }

    fn apply(theme: Theme, cx: &mut Context<Self>) {
        cx.set_global(theme);
        cx.refresh_windows();
    }
}

/// The theme called `name`, native or among the user's own.
fn theme_among(custom: &[(SharedString, ThemeFile)], name: &str) -> Option<Theme> {
    let native = NATIVE.iter().map(|(native, theme)| (*native, theme));
    let own = custom.iter().map(|(own, file)| (own.as_ref(), &file.theme));
    native
        .chain(own)
        .find(|(known, _)| *known == name)
        .map(|(_, theme)| *theme)
}

/// Whether the system is light.
fn system_light(cx: &Context<ThemeBook>) -> bool {
    matches!(
        cx.window_appearance(),
        WindowAppearance::Light | WindowAppearance::VibrantLight
    )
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
    fn reads_back_each_thickness_it_keeps() {
        for thickness in Thickness::ALL {
            assert_eq!(Thickness::kept(thickness.key()), Some(thickness));
        }
        assert_eq!(Thickness::kept("frosted"), None);
    }

    #[test]
    fn reads_back_each_corner_style_it_keeps() {
        for corners in CornerStyle::ALL {
            assert_eq!(kept_corners(corners_key(corners)), Some(corners));
        }
        assert_eq!(kept_corners("oval"), None);
    }

    #[test]
    fn names_are_fit_for_files_and_never_native() {
        assert_eq!(clean_name("Sun/set ✨"), "Sunset");
        assert_eq!(clean_name("  "), "My theme");
        assert_eq!(clean_name("Midnight"), "Midnight copy");
    }
}
