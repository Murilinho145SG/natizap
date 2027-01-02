//! Making a sticker of a picture: cutting it to a square with a clear
//! background, and writing it, with its sound, among those kept.

use std::path::Path;

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use natizap_drawing::Covered;
use natizap_playback::save_sound;
use natizap_protocol::{Media, Sticker};
use sha2::{Digest as _, Sha256};

use crate::frames::{EncodeError, Frame, encode};
use crate::shelf::{KeptSticker, Part, file_path_in};
use crate::words::Words;

/// A sticker's side: WhatsApp takes no other.
pub(crate) const SIDE: u32 = 512;
/// How much worse than it could be a sticker is written at most, in
/// hundredths, to tell it from others with its picture.
const MOST_WORSE: f32 = 9.0;
/// How round [`Cut::Rounded`]'s corners are.
const CORNER: f32 = 72.0;
/// How far in a picture can be zoomed.
pub(crate) const MOST_ZOOM: f32 = 4.0;

/// The shape a picture is cut to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cut {
    /// All of it, clear where it does not fill the square.
    Whole,
    /// A square with round corners.
    Rounded,
    /// A circle.
    Circle,
}

/// What of a picture the sticker shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Framing {
    pub(crate) cut: Cut,
    /// From 1, as much as the shape allows, to [`MOST_ZOOM`].
    pub(crate) zoom: f32,
    /// The point of the picture in the sticker's middle, as fractions of
    /// its width and height.
    pub(crate) center: (f32, f32),
}

impl Framing {
    /// The middle of the picture, as much of it as `cut` shows.
    pub(crate) fn new(cut: Cut) -> Self {
        Self {
            cut,
            zoom: 1.0,
            center: (0.5, 0.5),
        }
    }

    /// The side of the square shown, in the pixels of a `width` by
    /// `height` picture.
    fn span(self, width: f32, height: f32) -> f32 {
        let most = match self.cut {
            Cut::Whole => width.max(height),
            Cut::Rounded | Cut::Circle => width.min(height),
        };
        most / self.zoom.clamp(1.0, MOST_ZOOM)
    }

    /// Itself after the picture was dragged by `by`, in fractions of the
    /// sticker's side, never past the picture's edges.
    pub(crate) fn dragged(self, by: (f32, f32), source: &RgbaImage) -> Self {
        let (width, height) = dimensions(source);
        let span = self.span(width, height);
        Self {
            center: (
                held(self.center.0 - by.0 * span / width, span / width),
                held(self.center.1 - by.1 * span / height, span / height),
            ),
            ..self
        }
    }
}

/// `center` moved so `span` around it stays inside the picture, or the
/// middle when it is wider; both fractions of the picture's side.
fn held(center: f32, span: f32) -> f32 {
    if span >= 1.0 {
        0.5
    } else {
        center.clamp(span / 2.0, 1.0 - span / 2.0)
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a picture's sides are far below f32's exact range"
)]
fn dimensions(picture: &RgbaImage) -> (f32, f32) {
    (picture.width() as f32, picture.height() as f32)
}

/// The sticker `framing` makes of `source`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "every value is a pixel inside the picture or the sticker"
)]
fn draw(source: &RgbaImage, framing: Framing) -> RgbaImage {
    let (width, height) = dimensions(source);
    let framing = framing.dragged((0.0, 0.0), source);
    let span = framing.span(width, height);
    let scale = SIDE as f32 / span;
    // Where the square shown starts; before the picture when it is wider.
    let left = framing.center.0 * width - span / 2.0;
    let top = framing.center.1 * height - span / 2.0;
    let (from_x, from_y) = (left.max(0.0), top.max(0.0));
    let shown_width = (left + span).min(width) - from_x;
    let shown_height = (top + span).min(height) - from_y;
    let part = imageops::crop_imm(
        source,
        from_x as u32,
        from_y as u32,
        (shown_width.round() as u32).max(1),
        (shown_height.round() as u32).max(1),
    )
    .to_image();
    let sized = |length: f32| ((length * scale).round() as u32).clamp(1, SIDE);
    let part = imageops::resize(
        &part,
        sized(shown_width),
        sized(shown_height),
        FilterType::CatmullRom,
    );
    let mut sticker = RgbaImage::new(SIDE, SIDE);
    imageops::replace(
        &mut sticker,
        &part,
        ((from_x - left) * scale).round() as i64,
        ((from_y - top) * scale).round() as i64,
    );
    let radius = match framing.cut {
        Cut::Whole => return sticker,
        Cut::Rounded => CORNER,
        Cut::Circle => SIDE as f32 / 2.0,
    };
    for (x, y, Rgba([_, _, _, alpha])) in sticker.enumerate_pixels_mut() {
        *alpha = (f32::from(*alpha) * inside(x, y, radius)) as u8;
    }
    sticker
}

/// The sticker `framing` makes of `source`'s frames with `words` written on
/// it, and what each of them covers, as fractions of its sides.
pub(crate) fn compose(
    source: &[Frame],
    framing: Framing,
    words: &[Words],
) -> (Vec<Frame>, Vec<Option<Covered>>) {
    // Written once, however many frames they go over.
    let mut written = RgbaImage::new(SIDE, SIDE);
    let covered = words
        .iter()
        .map(|words| words.letter(&mut written))
        .collect();
    let frames = source
        .iter()
        .map(|frame| {
            let mut picture = draw(&frame.picture, framing);
            if !words.is_empty() {
                imageops::overlay(&mut picture, &written, 0, 0);
            }
            Frame { picture, ..*frame }
        })
        .collect();
    (frames, covered)
}

/// How much of the pixel at `x`, `y` is inside a sticker with corners of
/// `radius`, from 0 to 1.
#[expect(clippy::cast_precision_loss, reason = "a sticker is 512 pixels wide")]
fn inside(x: u32, y: u32, radius: f32) -> f32 {
    let half = SIDE as f32 / 2.0;
    let past = |at: u32| ((at as f32 + 0.5 - half).abs() - (half - radius)).max(0.0);
    (radius - past(x).hypot(past(y)) + 0.5).clamp(0.0, 1.0)
}

/// Why a sticker could not be made.
#[derive(Debug, thiserror::Error)]
pub(crate) enum MakeError {
    #[error(transparent)]
    Encode(#[from] EncodeError),
    #[error("could not write the sticker: {0}")]
    Write(#[from] std::io::Error),
    #[error("could not write its sound: {0}")]
    Sound(#[from] natizap_playback::RecordError),
}

/// Writes `frames`, a sticker as [`compose`] makes them, and the samples of
/// its `sound` in `dir`, where the shelf keeps stickers' files. A sticker
/// goes by its picture alone, so one that differs from another only in its
/// sound is written a little worse: it never takes the other's place.
pub(crate) fn write(
    dir: &Path,
    frames: &[Frame],
    sound: Option<&[f32]>,
) -> Result<KeptSticker, MakeError> {
    std::fs::create_dir_all(dir)?;
    let mut worse = 0.0;
    let (bytes, mut sticker, file) = loop {
        let bytes = encode(frames, worse)?;
        let sticker = Sticker::of(Media {
            mime: Some("image/webp".to_owned()),
            size: Some(bytes.len() as u64),
            width: Some(SIDE),
            height: Some(SIDE),
            file_sha256: Sha256::digest(&bytes).to_vec(),
            ..Media::default()
        });
        let file = file_path_in(dir, &sticker.hash, Part::Picture);
        let sounds = sound.is_some() || file_path_in(dir, &sticker.hash, Part::Sound).exists();
        if !file.exists() || !sounds || worse >= MOST_WORSE {
            break (bytes, sticker, file);
        }
        worse += 1.0;
    };
    std::fs::write(&file, &bytes)?;
    let mut sound_file = None;
    if let Some(samples) = sound {
        let path = file_path_in(dir, &sticker.hash, Part::Sound);
        let saved = save_sound(samples, &path)?;
        let written = std::fs::read(&path)?;
        sticker.sound = Some(Media {
            mime: Some("audio/ogg; codecs=opus".to_owned()),
            size: Some(written.len() as u64),
            // One under a second still plays.
            seconds: Some(saved.seconds.max(1)),
            file_sha256: Sha256::digest(&written).to_vec(),
            ..Media::default()
        });
        sound_file = Some(path);
    }
    Ok(KeptSticker {
        sticker,
        file: Some(file),
        sound_file,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frames::tests::moving_dot;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// Red on the left half, blue on the right.
    fn halves(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, _| {
            if x < width / 2 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 255, 255])
            }
        })
    }

    #[test]
    fn a_whole_picture_keeps_its_shape_on_a_clear_square() {
        let sticker = draw(&halves(800, 400), Framing::new(Cut::Whole));
        assert_eq!(sticker.dimensions(), (SIDE, SIDE));
        assert_eq!(sticker.get_pixel(256, 20)[3], 0, "clear above");
        assert_eq!(sticker.get_pixel(256, 490)[3], 0, "clear below");
        assert_eq!(*sticker.get_pixel(5, 256), Rgba([255, 0, 0, 255]));
        assert_eq!(*sticker.get_pixel(506, 256), Rgba([0, 0, 255, 255]));
    }

    #[test]
    fn a_circle_is_clear_in_the_corners_alone() {
        let sticker = draw(&halves(400, 400), Framing::new(Cut::Circle));
        assert_eq!(sticker.get_pixel(3, 3)[3], 0);
        assert_eq!(sticker.get_pixel(256, 2)[3], 255);
    }

    #[test]
    fn dragging_stops_at_the_picture_s_edge() {
        let source = halves(800, 400);
        let dragged = Framing::new(Cut::Rounded).dragged((5.0, 5.0), &source);
        let sticker = draw(&source, dragged);
        // All the way to the left, where everything is red and nothing is
        // clear.
        assert_eq!(*sticker.get_pixel(500, 256), Rgba([255, 0, 0, 255]));
        assert_eq!(*sticker.get_pixel(2, 256), Rgba([255, 0, 0, 255]));
    }

    #[test]
    fn a_sticker_made_here_is_kept_with_its_sound() -> TestResult {
        let dir = std::env::temp_dir().join("natizap-making-test");
        let picture = [Frame::still(halves(300, 300))];
        let (made, _) = compose(&picture, Framing::new(Cut::Rounded), &[]);
        let kept = write(&dir, &made, Some(&vec![0.1; 24_000]))?;
        assert!(kept.sendable());
        assert!(kept.sticker.media.only_here());
        assert!(kept.file.is_some_and(|file| file.exists()));
        let sound = kept.sound_file.ok_or("no sound written")?;
        let heard = natizap_playback::sound_samples(&sound, 48_000)?;
        assert!((23_000..26_000).contains(&heard.len()), "{}", heard.len());
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }

    #[test]
    fn another_sound_makes_another_sticker_and_leaves_the_first_alone() -> TestResult {
        let dir = std::env::temp_dir().join("natizap-making-again-test");
        let picture = [Frame::still(halves(300, 300))];
        let (made, _) = compose(&picture, Framing::new(Cut::Whole), &[]);
        let first = write(&dir, &made, Some(&vec![0.1; 24_000]))?;
        let sound = first.sound_file.ok_or("no sound written")?;
        let before = std::fs::read(&sound)?;
        let longer = write(&dir, &made, Some(&vec![0.1; 96_000]))?;
        let silent = write(&dir, &made, None)?;
        assert_ne!(longer.sticker.hash, first.sticker.hash);
        assert_ne!(silent.sticker.hash, first.sticker.hash);
        assert_eq!(std::fs::read(&sound)?, before);
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }

    #[test]
    fn words_stay_put_over_a_moving_picture() {
        let words = Words {
            text: "HELLO".to_owned(),
            ..Words::new(&[])
        };
        let frames = moving_dot(3);
        let framing = Framing::new(Cut::Whole);
        let (made, _) = compose(&frames, framing, std::slice::from_ref(&words));
        // The dot moves above this, and the words are written below.
        let lettered = |frame: &Frame| {
            let pixels = frame.picture.enumerate_pixels();
            let pixels = pixels.filter(|(_, y, _)| *y > 330);
            pixels.map(|(_, _, pixel)| *pixel).collect::<Vec<_>>()
        };
        assert!(lettered(&made[0]).iter().any(|pixel| pixel[3] == 255));
        assert!(
            made.iter()
                .all(|frame| lettered(frame) == lettered(&made[0]))
        );
        assert_eq!(made[1].lasts, frames[1].lasts);
        assert_ne!(made[0].picture, made[1].picture, "it still moves");
    }
}
