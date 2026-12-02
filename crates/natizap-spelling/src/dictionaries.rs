//! Where the dictionaries come from: the system's Hunspell ones when it
//! has them, else those of `LibreOffice`, downloaded once into natizap's
//! data folder and checked.

use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};

use crate::SpellingError;

/// A language checked, as Hunspell names its files.
pub(crate) struct Language {
    /// The files' name, e.g. `pt_BR` for `pt_BR.aff` and `pt_BR.dic`.
    name: &'static str,
    /// Its folder in `LibreOffice`'s dictionaries.
    folder: &'static str,
    /// The SHA-256 of its `.aff` and `.dic` at [`COMMIT`].
    sums: [&'static str; 2],
}

/// The languages natizap checks: Brazilian Portuguese and English.
pub(crate) const LANGUAGES: [Language; 2] = [
    Language {
        name: "pt_BR",
        folder: "pt_BR",
        sums: [
            "21d8ad2a769a60e17e2b5ea4ef11d4d593a58b9e2a82d642ef82d6a4c5523865",
            "a38bfb26b68ece2834e79fe83e48d5792652970ace12db89d1b9674bf9933183",
        ],
    },
    Language {
        name: "en_US",
        folder: "en",
        sums: [
            "e746c882dd6f303c2c46e7452804b9201115a6942cfeb15f18f8edf774d2e24e",
            "f0b1a234bd178bdd01875b2a392a9647f888b8fe879f79c52aae62c2759b3647",
        ],
    },
];

/// The commit of `LibreOffice`'s dictionaries the files are taken from,
/// so what is downloaded is what was checked.
const COMMIT: &str = "79195b017e6d70151337856c59e7d13d311d6630";

/// Where systems keep Hunspell dictionaries.
const SYSTEM: &[&str] = &[
    "/usr/share/hunspell",
    "/usr/share/myspell",
    "/usr/share/myspell/dicts",
    "/usr/local/share/hunspell",
    "/opt/homebrew/share/hunspell",
];

impl Language {
    /// Its `.aff` and `.dic` in the first of the system's folders or
    /// `own` that holds both.
    pub(crate) fn find(&self, own: &Path) -> Option<[PathBuf; 2]> {
        SYSTEM
            .iter()
            .map(PathBuf::from)
            .chain([own.to_owned()])
            .map(|dir| self.files(&dir))
            .find(|files| files.iter().all(|file| file.is_file()))
    }

    fn files(&self, dir: &Path) -> [PathBuf; 2] {
        ["aff", "dic"].map(|extension| dir.join(format!("{}.{extension}", self.name)))
    }

    /// Downloads its files into `own`, checking each.
    pub(crate) fn download(&self, own: &Path) -> Result<[PathBuf; 2], SpellingError> {
        fs::create_dir_all(own).map_err(|source| SpellingError::io(own, source))?;
        let files = self.files(own);
        for ((file, sum), extension) in files.iter().zip(self.sums).zip(["aff", "dic"]) {
            if file.is_file() {
                continue;
            }
            let name = format!("{}.{extension}", self.name);
            let url = format!(
                "https://raw.githubusercontent.com/LibreOffice/dictionaries/{COMMIT}/{}/{name}",
                self.folder
            );
            let mut bytes = Vec::new();
            ureq::get(&url)
                .call()?
                .body_mut()
                .as_reader()
                .read_to_end(&mut bytes)
                .map_err(|source| SpellingError::io(file, source))?;
            if format!("{:x}", Sha256::digest(&bytes)) != sum {
                return Err(SpellingError::Checksum(name));
            }
            // Renamed only once whole, so a half download is never read.
            let partial = file.with_extension("part");
            File::create(&partial)
                .and_then(|mut out| out.write_all(&bytes))
                .and_then(|()| fs::rename(&partial, file))
                .map_err(|source| SpellingError::io(file, source))?;
        }
        Ok(files)
    }
}
