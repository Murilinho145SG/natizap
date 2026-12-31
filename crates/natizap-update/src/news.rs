//! What each version brought, and which of it this copy has shown. It goes
//! by the version running, not by the updater having installed it, so a
//! copy updated by hand or by a package manager tells its news too.

use std::path::{Path, PathBuf};

use gpui::{AppContext as _, Context};
use semver::Version;

use editions::EDITIONS;

mod editions;
mod view;

pub use view::{NewsClosed, NewsPlace, NewsPlaceWanted, ShowNews, WhatsNew, hotkeys};

/// The last version that did not keep which news it had shown.
const BEFORE_NEWS: Version = Version::new(0, 14, 0);

/// The most highlights shown at once: after skipping several versions, the
/// newest say enough.
const MOST: usize = 5;

/// The highlights of one version.
#[derive(Debug)]
pub(crate) struct Edition {
    pub(crate) version: Version,
    pub(crate) highlights: &'static [Highlight],
}

/// One thing a version brought.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Highlight {
    pub(crate) title: &'static str,
    /// What it does, in a sentence.
    pub(crate) text: &'static str,
    /// The file of that version's release showing it in use.
    pub(crate) video: &'static str,
    /// Where it is, when a button can lead there.
    pub(crate) place: Option<NewsPlace>,
}

/// A highlight, and the version that brought it.
pub(crate) type Shown = (&'static Version, &'static Highlight);

/// Remembers which versions' news was shown.
#[derive(Debug)]
pub struct News {
    running: Version,
    /// The version whose news was last shown.
    seen: Version,
    /// Where that is kept.
    path: PathBuf,
    /// Where the videos stay while they are shown.
    videos: PathBuf,
}

impl News {
    /// Reads from `data_dir` what was shown. `used_before` says whether
    /// natizap ran there already: a first install has no news.
    pub fn new(data_dir: &Path, used_before: bool, cx: &mut Context<Self>) -> Self {
        let running = running();
        let path = data_dir.join("news.conf");
        let kept = std::fs::read_to_string(&path).ok();
        let news = Self {
            seen: seen(kept.as_deref(), used_before, &running),
            running,
            path,
            videos: data_dir.join("updates").join("news"),
        };
        if kept.is_none() {
            news.keep(cx);
        }
        // Left by a natizap closed while it showed its news.
        remove_videos(news.videos.clone(), cx);
        news
    }

    /// Whether the version running has news not shown yet.
    #[must_use]
    pub fn waiting(&self) -> bool {
        !missed(&EDITIONS, &self.seen, &self.running).is_empty()
    }

    /// The highlights to show: those not shown yet, or, asked for again,
    /// the newest version's that had any.
    pub(crate) fn to_show(&self) -> Vec<Shown> {
        let missed = missed(&EDITIONS, &self.seen, &self.running);
        if missed.is_empty() {
            latest(&EDITIONS, &self.running)
        } else {
            missed
        }
    }

    /// Counts the news of the version running as shown.
    pub(crate) fn shown(&mut self, cx: &mut Context<Self>) {
        if self.seen < self.running {
            self.seen = self.running.clone();
            self.keep(cx);
        }
    }

    /// The page with everything the version running changed.
    #[must_use]
    pub fn notes(&self) -> String {
        format!(
            "{}/releases/tag/v{}",
            env!("CARGO_PKG_REPOSITORY"),
            self.running
        )
    }

    /// The version running.
    pub(crate) fn running(&self) -> &Version {
        &self.running
    }

    pub(crate) fn videos(&self) -> &Path {
        &self.videos
    }

    fn keep(&self, cx: &mut Context<Self>) {
        let (path, text) = (self.path.clone(), format!("seen={}\n", self.seen));
        cx.background_spawn(async move {
            if let Err(error) = std::fs::write(&path, text) {
                tracing::warn!(%error, "could not keep which news was shown");
            }
        })
        .detach();
    }
}

/// Deletes the videos in `dir`: each is seen once.
pub(crate) fn remove_videos(dir: PathBuf, cx: &gpui::App) {
    cx.background_spawn(async move {
        match std::fs::remove_dir_all(&dir) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                tracing::warn!(%error, "could not delete the news' videos");
            }
            _ => {}
        }
    })
    .detach();
}

/// The version of this natizap.
pub(crate) fn running() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version::new(0, 0, 0))
}

/// The version whose news was last shown, as `news.conf` keeps it.
fn seen(kept: Option<&str>, used_before: bool, running: &Version) -> Version {
    kept.and_then(|kept| kept.trim().strip_prefix("seen="))
        .and_then(|version| Version::parse(version).ok())
        .unwrap_or_else(|| {
            if used_before {
                BEFORE_NEWS
            } else {
                running.clone()
            }
        })
}

/// The highlights of the versions after `seen` up to `running`, the newest
/// first. `editions` are in that order.
fn missed(editions: &'static [Edition], seen: &Version, running: &Version) -> Vec<Shown> {
    editions
        .iter()
        .filter(|edition| edition.version > *seen && edition.version <= *running)
        .flat_map(Edition::shown)
        .take(MOST)
        .collect()
}

/// The highlights of the newest version up to `running` that had any.
fn latest(editions: &'static [Edition], running: &Version) -> Vec<Shown> {
    editions
        .iter()
        .filter(|edition| edition.version <= *running)
        .map(|edition| edition.shown().take(MOST).collect::<Vec<_>>())
        .find(|shown| !shown.is_empty())
        .unwrap_or_default()
}

impl Edition {
    fn shown(&'static self) -> impl Iterator<Item = Shown> {
        self.highlights
            .iter()
            .map(|highlight| (&self.version, highlight))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn highlight(title: &'static str) -> Highlight {
        Highlight {
            title,
            text: "",
            video: "",
            place: None,
        }
    }

    static MADE_UP: [Edition; 3] = [
        Edition {
            version: Version::new(2, 0, 0),
            highlights: &[highlight("f"), highlight("e"), highlight("d")],
        },
        Edition {
            version: Version::new(1, 1, 0),
            highlights: &[highlight("c"), highlight("b"), highlight("z")],
        },
        Edition {
            version: Version::new(1, 0, 0),
            highlights: &[highlight("a")],
        },
    ];

    fn titles(shown: &[Shown]) -> String {
        shown.iter().map(|(_, highlight)| highlight.title).collect()
    }

    #[test]
    fn gathers_the_versions_skipped_newest_first_and_stays_short() {
        let since = |seen, running| titles(&missed(&MADE_UP, &seen, &running));
        assert_eq!(since(Version::new(0, 9, 0), Version::new(1, 1, 0)), "cbza");
        assert_eq!(since(Version::new(0, 9, 0), Version::new(2, 0, 1)), "fedcb");
        assert_eq!(since(Version::new(1, 1, 0), Version::new(2, 0, 0)), "fed");
    }

    #[test]
    fn a_version_without_highlights_has_no_news_but_shows_the_last_ones_when_asked() {
        let fixes = Version::new(2, 0, 1);
        assert_eq!(
            titles(&missed(&MADE_UP, &Version::new(2, 0, 0), &fixes)),
            ""
        );
        assert_eq!(titles(&latest(&MADE_UP, &fixes)), "fed");
        assert_eq!(titles(&latest(&MADE_UP, &Version::new(0, 9, 0))), "");
    }

    #[test]
    fn a_first_install_has_no_news_and_an_update_does() {
        let running = Version::new(2, 0, 0);
        assert_eq!(seen(None, false, &running), running);
        assert_eq!(seen(None, true, &running), BEFORE_NEWS);
        assert_eq!(
            seen(Some("seen=1.1.0\n"), true, &running),
            Version::new(1, 1, 0)
        );
        // A file no natizap wrote does not hide the news.
        assert_eq!(seen(Some("?"), true, &running), BEFORE_NEWS);
    }
}
