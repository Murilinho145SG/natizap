//! Lottie stickers made into pictures: a zip holding the animation as
//! JSON, drawn here frame by frame.
//!
//! Anyone can send one, so it is read by Rust code alone, and what it may
//! take is bounded: the size of its JSON, its frames and the time spent
//! drawing them.

use std::io::{Cursor, Read as _};
use std::time::{Duration, Instant};

use image::{Delay, Frame, RgbaImage};
use rasterlottie::{Animation, RasterlottieError, RenderConfig, Renderer, Rgba8};

/// Where WhatsApp puts the animation in a sticker's zip.
const ANIMATION: &str = "animation/animation.json";
/// The most JSON read from a sticker; real ones hold well under one.
const MOST_JSON: u64 = 8 * 1024 * 1024;
/// Frames drawn a second: smooth enough at a sticker's size, and half of
/// what most animations define, as every frame is kept in memory.
const RATE: f32 = 20.0;
/// The most frames kept: five seconds. A longer animation starts over
/// there.
const MOST_FRAMES: u16 = 100;
/// The longest side frames are drawn at.
const MOST_SIDE: u32 = 256;
/// How long drawing may take before giving up.
const PATIENCE: Duration = Duration::from_secs(10);

/// Why a Lottie sticker cannot be drawn.
#[derive(Debug, thiserror::Error)]
pub(crate) enum LottieError {
    #[error("the sticker's file could not be opened: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("the sticker's animation could not be read: {0}")]
    Read(#[from] std::io::Error),
    #[error("the sticker's animation is too large")]
    TooLarge,
    #[error("the sticker has no picture to show")]
    Empty,
    #[error("the sticker takes too long to draw")]
    TooSlow,
    #[error("the sticker could not be drawn: {0}")]
    Draw(#[from] RasterlottieError),
}

/// Whether `bytes` start as a Lottie sticker does: as a zip.
pub(crate) fn is_lottie(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

/// The frames of the Lottie sticker `bytes`, no side longer than `side`.
///
/// Blocks while it draws; run it off the UI thread.
pub(crate) fn frames(bytes: &[u8], side: u32) -> Result<Vec<Frame>, LottieError> {
    let animation = Animation::from_json_str(&animation_json(bytes)?)?;
    let longest = animation.width.max(animation.height);
    let seconds = animation.duration_seconds();
    if longest == 0 || !seconds.is_finite() {
        return Err(LottieError::Empty);
    }
    let count = frame_count(seconds);
    let step = animation.frame_rate / RATE;
    let config = RenderConfig::new(Rgba8::TRANSPARENT, scale(longest, side.min(MOST_SIDE)));
    let first = animation.in_point;
    let delay = Delay::from_saturating_duration(Duration::from_secs_f32(1.0 / RATE));
    let renderer = Renderer::default();
    let prepared = renderer.prepare(&animation)?;
    let started = Instant::now();
    (0..count)
        .map(|index| {
            if started.elapsed() > PATIENCE {
                return Err(LottieError::TooSlow);
            }
            let drawn = prepared.render_frame(first + step * f32::from(index), config)?;
            let mut picture = RgbaImage::from_raw(drawn.width, drawn.height, drawn.pixels)
                .ok_or(LottieError::Empty)?;
            unmultiply(&mut picture);
            Ok(Frame::from_parts(picture, 0, 0, delay))
        })
        .collect()
}

/// Undoes the transparency the renderer works into its colours: a picture
/// keeps the two apart.
fn unmultiply(picture: &mut RgbaImage) {
    for pixel in picture.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0;
        if alpha != 0 && alpha != u8::MAX {
            let whole = |part: u8| {
                let whole = u32::from(part) * 255 / u32::from(alpha);
                u8::try_from(whole).unwrap_or(u8::MAX)
            };
            pixel.0 = [whole(red), whole(green), whole(blue), alpha];
        }
    }
}

/// How many frames to draw of an animation `seconds` long: one at least.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to what a u16 holds first"
)]
fn frame_count(seconds: f32) -> u16 {
    (seconds * RATE).round().clamp(1.0, f32::from(MOST_FRAMES)) as u16
}

/// What to draw a canvas `longest` pixels long at, to fit in `side`.
#[expect(
    clippy::cast_precision_loss,
    reason = "sides are far below what f32 holds exactly"
)]
fn scale(longest: u32, side: u32) -> f32 {
    // A hair under, so that rounding up stays within the side.
    (side as f32 / longest as f32 * 0.999).min(1.0)
}

/// The animation in the sticker's zip.
fn animation_json(bytes: &[u8]) -> Result<String, LottieError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut json = String::new();
    // Read no further than the limit whatever size the zip claims.
    let read = archive
        .by_name(ANIMATION)?
        .take(MOST_JSON + 1)
        .read_to_string(&mut json)?;
    if read as u64 > MOST_JSON {
        return Err(LottieError::TooLarge);
    }
    Ok(json)
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// A sticker `frames` long at 60 a second: a red square on its left
    /// that fades away, on a canvas 512 wide and 256 high.
    fn sticker(frames: u32) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let json = format!(
            r#"{{"v":"5.7.6","fr":60,"ip":0,"op":{frames},"w":512,"h":256,"assets":[],"layers":[
                {{"ty":4,"ind":1,"ip":0,"op":{frames},"st":0,"ks":{{
                    "o":{{"a":1,"k":[{{"t":0,"s":[100],"i":{{"x":[1],"y":[1]}},"o":{{"x":[0],"y":[0]}}}},{{"t":{frames},"s":[0]}}]}},
                    "p":{{"a":0,"k":[0,0,0]}},"a":{{"a":0,"k":[0,0,0]}},"s":{{"a":0,"k":[100,100,100]}},"r":{{"a":0,"k":0}}
                }},"shapes":[{{"ty":"gr","it":[
                    {{"ty":"rc","p":{{"a":0,"k":[128,128]}},"s":{{"a":0,"k":[256,256]}},"r":{{"a":0,"k":0}}}},
                    {{"ty":"fl","c":{{"a":0,"k":[1,0,0,1]}},"o":{{"a":0,"k":100}}}},
                    {{"ty":"tr","p":{{"a":0,"k":[0,0]}},"a":{{"a":0,"k":[0,0]}},"s":{{"a":0,"k":[100,100]}},"r":{{"a":0,"k":0}},"o":{{"a":0,"k":100}}}}
                ]}}]}}
            ]}}"#
        );
        zipped(ANIMATION, json.as_bytes())
    }

    fn zipped(name: &str, bytes: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        archive.start_file(name, zip::write::SimpleFileOptions::default())?;
        archive.write_all(bytes)?;
        Ok(archive.finish()?.into_inner())
    }

    #[test]
    fn draws_a_sticker_moving_no_bigger_than_asked() -> TestResult {
        let bytes = sticker(60)?;
        assert!(is_lottie(&bytes));
        let drawn = frames(&bytes, 384)?;
        assert_eq!(drawn.len(), 20);
        let (first, later) = (drawn[0].buffer(), drawn[10].buffer());
        assert_eq!(first.dimensions(), (256, 128));
        assert_eq!(first.get_pixel(20, 64).0, [255, 0, 0, 255]);
        assert_eq!(first.get_pixel(200, 64).0[3], 0);
        // Half gone, its red as strong as before: pictures keep colours
        // and transparency apart.
        let faded = later.get_pixel(20, 64).0;
        assert!((100..156).contains(&faded[3]), "{faded:?}");
        assert!(faded[0] > 250, "{faded:?}");
        Ok(())
    }

    #[test]
    fn keeps_only_the_start_of_a_long_animation() -> TestResult {
        assert_eq!(
            frames(&sticker(60 * 60)?, 64)?.len(),
            usize::from(MOST_FRAMES)
        );
        Ok(())
    }

    #[test]
    fn refuses_what_is_no_sticker_or_is_too_large() -> TestResult {
        assert!(matches!(
            frames(&zipped("other.json", b"{}")?, 256),
            Err(LottieError::Zip(_))
        ));
        assert!(matches!(
            frames(&zipped(ANIMATION, b"not an animation")?, 256),
            Err(LottieError::Draw(_))
        ));
        let huge = vec![b' '; usize::try_from(MOST_JSON)? + 1];
        assert!(matches!(
            frames(&zipped(ANIMATION, &huge)?, 256),
            Err(LottieError::TooLarge)
        ));
        Ok(())
    }
}
