//! Spelling, checked on this computer: Hunspell dictionaries of Brazilian
//! Portuguese and English, read with `spellbook`, and the words the user
//! taught them.
//!
//! [`Spelling`] finds the dictionaries (the system's, else those of
//! `LibreOffice`, downloaded once into natizap's data folder), loads them
//! off the UI thread and hands out the [`Speller`] that checks text and
//! suggests corrections. One serves every account and every text field.

mod dictionaries;
mod speller;
mod words;

use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{AppContext as _, Context, Task};
use spellbook::Dictionary;

use crate::dictionaries::LANGUAGES;
pub use crate::speller::Speller;

/// What can go wrong getting the dictionaries.
#[derive(Debug, thiserror::Error)]
pub enum SpellingError {
    /// Reading or writing a file.
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// Downloading a dictionary.
    #[error("could not download a dictionary: {0}")]
    Download(#[from] ureq::Error),
    /// A dictionary downloaded is not the one expected.
    #[error("{0} is not the dictionary expected")]
    Checksum(String),
    /// A dictionary's files do not parse.
    #[error("{0} does not read as a dictionary")]
    Parse(String),
}

impl SpellingError {
    fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_owned(),
            source,
        }
    }
}

/// Where the dictionaries are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellingState {
    /// Being read.
    Loading,
    /// Being downloaded, the system having none.
    Downloading,
    /// Checking.
    Ready,
    /// Missing and not downloaded: spelling goes unchecked.
    Unavailable,
}

/// The dictionaries natizap checks spelling with, once loaded. Notifies
/// observers when they are ready and when the user teaches it a word.
pub struct Spelling {
    speller: Option<Arc<Speller>>,
    state: SpellingState,
    /// Where the dictionaries the system lacks are kept.
    own: PathBuf,
    /// Where the words the user taught it are kept, one per line.
    learned: PathBuf,
    /// Loading the dictionaries, once something is to be checked.
    loading: Option<Task<()>>,
}

impl std::fmt::Debug for Spelling {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Spelling")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl Spelling {
    /// The dictionaries kept in `data_dir`, beside those of the system, and
    /// the words the user taught it, kept there too. Nothing is read until
    /// something is to be checked: the dictionaries take tens of megabytes.
    #[must_use]
    pub fn new(data_dir: &Path) -> Self {
        Self {
            speller: None,
            state: SpellingState::Loading,
            own: data_dir.join("dictionaries"),
            learned: data_dir.join("spelling.txt"),
            loading: None,
        }
    }

    /// The speller, once the dictionaries are loaded: the first call
    /// starts loading them, downloading those the system lacks, and
    /// observers are notified when they are ready.
    pub fn speller(&mut self, cx: &mut Context<Self>) -> Option<Arc<Speller>> {
        if self.loading.is_none() {
            self.loading = Some(self.load(cx));
        }
        self.speller.clone()
    }

    /// The speller, if the dictionaries were loaded already.
    #[must_use]
    pub fn loaded(&self) -> Option<Arc<Speller>> {
        self.speller.clone()
    }

    fn load(&self, cx: &mut Context<Self>) -> Task<()> {
        let (own, reading) = (self.own.clone(), self.learned.clone());
        cx.spawn(async move |this, cx| {
            let found = {
                let own = own.clone();
                cx.background_spawn(async move {
                    LANGUAGES
                        .iter()
                        .map(|language| language.find(&own))
                        .collect::<Vec<_>>()
                })
                .await
            };
            if found.iter().any(Option::is_none)
                && this
                    .update(cx, |spelling, cx| {
                        spelling.state = SpellingState::Downloading;
                        cx.notify();
                    })
                    .is_err()
            {
                return;
            }
            let loaded = cx
                .background_spawn(async move { load(found, &own, &reading) })
                .await;
            let _ = this.update(cx, |spelling, cx| {
                match loaded {
                    Ok(speller) => {
                        spelling.speller = Some(Arc::new(speller));
                        spelling.state = SpellingState::Ready;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "spelling goes unchecked");
                        spelling.state = SpellingState::Unavailable;
                    }
                }
                cx.notify();
            });
        })
    }

    /// Where the dictionaries are.
    #[must_use]
    pub fn state(&self) -> SpellingState {
        self.state
    }

    /// Takes `word` as right from now on, here and in later runs.
    pub fn learn(&mut self, word: &str, cx: &mut Context<Self>) {
        let Some(speller) = &self.speller else {
            return;
        };
        if !speller.learn(word) {
            return;
        }
        let (path, line) = (self.learned.clone(), format!("{}\n", word.to_lowercase()));
        cx.background_spawn(async move {
            let kept = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .and_then(|mut file| file.write_all(line.as_bytes()));
            if let Err(error) = kept {
                tracing::warn!(%error, "could not keep a word learned");
            }
        })
        .detach();
        cx.notify();
    }
}

/// Reads the dictionaries `found`, downloading into `own` each missing,
/// and the words learned, kept at `learned`. A language that cannot be
/// had is left out; with none, spelling goes unchecked.
fn load(
    found: Vec<Option<[PathBuf; 2]>>,
    own: &Path,
    learned: &Path,
) -> Result<Speller, SpellingError> {
    let mut dictionaries = Vec::new();
    let mut failure = None;
    for (language, files) in LANGUAGES.iter().zip(found) {
        let read = files
            .map_or_else(|| language.download(own), Ok)
            .and_then(|[aff, dic]| {
                let text = |path: &Path| {
                    std::fs::read(path)
                        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                        .map_err(|source| SpellingError::io(path, source))
                };
                Dictionary::new(&text(&aff)?, &text(&dic)?)
                    .map_err(|_| SpellingError::Parse(dic.display().to_string()))
            });
        match read {
            Ok(dictionary) => dictionaries.push(dictionary),
            Err(error) => {
                tracing::warn!(%error, "a language's spelling goes unchecked");
                failure = Some(error);
            }
        }
    }
    if dictionaries.is_empty()
        && let Some(error) = failure
    {
        return Err(error);
    }
    let learned: HashSet<String> = std::fs::read_to_string(learned)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(Speller::new(dictionaries, learned))
}
