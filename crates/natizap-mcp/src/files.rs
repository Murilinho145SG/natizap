//! The files agents may send: those inside the one folder the user chose,
//! and nothing else on the computer, so that a misled agent cannot send a
//! private file away.

use std::path::{Path, PathBuf};

/// Why a file is not sent. Agents read it.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Refused {
    #[error("there is no file at {0}")]
    Missing(PathBuf),
    #[error("{0} is not a file")]
    NotAFile(PathBuf),
    #[error("natizap lets agents send only the files in {0}: put the file there first")]
    Outside(PathBuf),
}

/// The file `path` names, when it lies inside `folder`; a relative path
/// starts there. Links are followed first, so none leads out of the
/// folder.
///
/// Blocks on the disk; run it off the UI thread.
pub(crate) fn within(folder: &Path, path: &Path) -> Result<PathBuf, Refused> {
    let inside = folder
        .canonicalize()
        .map_err(|_| Refused::Missing(folder.to_owned()))?;
    let Ok(file) = inside.join(path).canonicalize() else {
        // Said alike whether or not something is there: what lies outside
        // is not the agent's to find out.
        return Err(if path.is_absolute() && !path.starts_with(folder) {
            Refused::Outside(folder.to_owned())
        } else {
            Refused::Missing(path.to_owned())
        });
    };
    if !file.starts_with(&inside) {
        return Err(Refused::Outside(folder.to_owned()));
    }
    if !file.is_file() {
        return Err(Refused::NotAFile(path.to_owned()));
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// A folder to send from, named after the test, holding `notes.pdf`,
    /// with `secret.txt` beside it.
    fn folder(test: &str) -> std::io::Result<PathBuf> {
        let base =
            std::env::temp_dir().join(format!("natizap-files-{}-{test}", std::process::id()));
        let folder = base.join("outgoing");
        std::fs::create_dir_all(folder.join("more"))?;
        std::fs::write(folder.join("notes.pdf"), b"%PDF-1.4")?;
        std::fs::write(base.join("secret.txt"), b"secret")?;
        Ok(folder)
    }

    #[test]
    fn finds_a_file_in_the_folder_by_its_path_or_its_name() -> TestResult {
        let folder = folder("inside")?;
        let file = folder.join("notes.pdf").canonicalize()?;
        assert_eq!(within(&folder, &folder.join("notes.pdf"))?, file);
        assert_eq!(within(&folder, Path::new("notes.pdf"))?, file);
        Ok(())
    }

    #[test]
    fn refuses_what_lies_outside_however_it_is_named() -> TestResult {
        let folder = folder("outside")?;
        let secret = folder.with_file_name("secret.txt");
        for path in [
            secret.as_path(),
            Path::new("../secret.txt"),
            &folder.join("../secret.txt"),
            &folder.with_file_name("not-there.txt"),
        ] {
            assert!(
                matches!(within(&folder, path), Err(Refused::Outside(_))),
                "{}",
                path.display()
            );
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_link_leading_out() -> TestResult {
        let folder = folder("link")?;
        let link = folder.join("link.txt");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(folder.with_file_name("secret.txt"), &link)?;
        assert!(matches!(within(&folder, &link), Err(Refused::Outside(_))));
        Ok(())
    }

    #[test]
    fn refuses_a_missing_file_and_a_folder() -> TestResult {
        let folder = folder("missing")?;
        assert!(matches!(
            within(&folder, Path::new("gone.pdf")),
            Err(Refused::Missing(_))
        ));
        assert!(matches!(
            within(&folder, Path::new("more")),
            Err(Refused::NotAFile(_))
        ));
        Ok(())
    }
}
