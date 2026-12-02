//! Text read from pictures on this computer, so photos are found by the
//! words in them: `ocrs` and its two models, downloaded once into
//! natizap's models folder when the user turns it on.
//!
//! [`TextModels`] fetches and checks the models; [`TextReader`], loaded
//! from them, reads a picture. Both block: run them off the UI thread.

use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use ocrs::{ImageSource, OcrEngine, OcrEngineParams};
use rten::Model;
use sha2::{Digest as _, Sha256};

/// About how much the models weigh, to tell the user before downloading.
pub const MODELS_MEGABYTES: u32 = 12;

/// Where the models come from. Their maker asks those shipping them to
/// keep their own copy should the address go; each file's checksum makes
/// sure a moved one is not taken for them.
const BASE_URL: &str = "https://ocrs-models.s3-accelerate.amazonaws.com";

/// Each model's file, and its SHA-256.
const MODELS: [(&str, &str); 2] = [
    (
        "text-detection.onnx",
        "a917b23dbd9524b465df7e922641b3ff2981623df4ded5a0234004ef2fee7cfe",
    ),
    (
        "text-recognition.onnx",
        "86c145c2edb96c8caed5b1ebb8f44d706408922211451c309c625157dd6061c5",
    ),
];

/// What can go wrong reading text from pictures.
#[derive(Debug, thiserror::Error)]
pub enum OcrError {
    /// Reading or writing a file.
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// Downloading a model.
    #[error("could not download a model: {0}")]
    Download(#[from] ureq::Error),
    /// A model downloaded is not the one expected.
    #[error("{0} is not the model expected")]
    Checksum(&'static str),
    /// A model does not load.
    #[error("a model does not load: {0}")]
    Model(String),
    /// A picture does not decode.
    #[error("the picture does not decode: {0}")]
    Picture(#[from] image::ImageError),
    /// The engine failed on a picture.
    #[error("could not read the picture: {0}")]
    Reading(String),
}

impl OcrError {
    fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_owned(),
            source,
        }
    }
}

/// The models text is read with, in a folder.
#[derive(Debug, Clone)]
pub struct TextModels {
    dir: PathBuf,
}

impl TextModels {
    /// The models kept in `dir`, whether there yet or not.
    #[must_use]
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            dir: dir.to_owned(),
        }
    }

    /// Whether both models are downloaded.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        MODELS.iter().all(|(name, _)| self.dir.join(name).is_file())
    }

    /// Downloads the models missing, checking each.
    ///
    /// # Errors
    ///
    /// Fails on the network, on the disk, or when a download is not the
    /// model expected; nothing is kept then.
    pub fn download(&self) -> Result<(), OcrError> {
        fs::create_dir_all(&self.dir).map_err(|source| OcrError::io(&self.dir, source))?;
        for (name, sum) in MODELS {
            let path = self.dir.join(name);
            if path.is_file() {
                continue;
            }
            let mut bytes = Vec::new();
            ureq::get(format!("{BASE_URL}/{name}"))
                .call()?
                .body_mut()
                .as_reader()
                .read_to_end(&mut bytes)
                .map_err(|source| OcrError::io(&path, source))?;
            if format!("{:x}", Sha256::digest(&bytes)) != sum {
                return Err(OcrError::Checksum(name));
            }
            // Renamed only once whole, so a half download is never loaded.
            let partial = path.with_extension("part");
            File::create(&partial)
                .and_then(|mut file| file.write_all(&bytes))
                .and_then(|()| fs::rename(&partial, &path))
                .map_err(|source| OcrError::io(&path, source))?;
        }
        Ok(())
    }

    /// The reader, its models loaded.
    ///
    /// # Errors
    ///
    /// Fails when a model is missing or does not load.
    pub fn load(&self) -> Result<TextReader, OcrError> {
        let [detection, recognition] = MODELS.map(|(name, _)| {
            Model::load_file(self.dir.join(name))
                .map_err(|error| OcrError::Model(error.to_string()))
        });
        let engine = OcrEngine::new(OcrEngineParams {
            detection_model: Some(detection?),
            recognition_model: Some(recognition?),
            ..OcrEngineParams::default()
        })
        .map_err(|error| OcrError::Model(error.to_string()))?;
        Ok(TextReader { engine })
    }
}

/// Reads the text in pictures.
pub struct TextReader {
    engine: OcrEngine,
}

impl std::fmt::Debug for TextReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextReader").finish_non_exhaustive()
    }
}

impl TextReader {
    /// The text in the picture at `path`, a line of it per line, empty
    /// when it holds none. The models know Latin letters without accents.
    ///
    /// # Errors
    ///
    /// Fails when the picture cannot be read or decoded.
    pub fn read(&self, path: &Path) -> Result<String, OcrError> {
        let picture = image::open(path)?.into_rgb8();
        let source = ImageSource::from_bytes(picture.as_raw(), picture.dimensions())
            .map_err(|error| OcrError::Reading(error.to_string()))?;
        let input = self
            .engine
            .prepare_input(source)
            .map_err(|error| OcrError::Reading(error.to_string()))?;
        self.engine
            .get_text(&input)
            .map_err(|error| OcrError::Reading(error.to_string()))
    }
}
