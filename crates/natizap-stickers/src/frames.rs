//! The pictures a sticker is made of, one or an animation's, read from a
//! file and written as WhatsApp takes them.

use std::io::Cursor;
use std::path::Path;
use std::time::Duration;

use image::codecs::webp::WebPDecoder;
use image::imageops::FilterType;
use image::{
    AnimationDecoder as _, DynamicImage, ImageDecoder as _, ImageFormat, ImageReader, Rgba,
    RgbaImage,
};

use crate::making::SIDE;

/// How big a sticker may be, still and animated; WhatsApp refuses bigger
/// ones.
const MOST_BYTES: usize = 100_000;
const MOST_ANIMATED_BYTES: usize = 500_000;
/// How good a still picture is kept, the best that fits.
const QUALITIES: [f32; 6] = [90.0, 75.0, 60.0, 45.0, 30.0, 10.0];
/// Of how many frames an animation keeps one, and how good, the best that
/// fits: a few frames less show less than pictures gone blocky.
const MOVING_QUALITIES: [(usize, f32); 8] = [
    (1, 80.0),
    (1, 60.0),
    (1, 40.0),
    (2, 60.0),
    (2, 40.0),
    (3, 40.0),
    (4, 30.0),
    (4, 10.0),
];
/// How many frames tell about how big the whole animation comes out: each
/// try at all of them takes seconds.
const SAMPLE: usize = 6;
/// Bigger pictures are shrunk to this side first: they redraw as they are
/// dragged.
const WORKING_SIDE: u32 = 1600;
/// The longest animation WhatsApp takes.
const LONGEST: Duration = Duration::from_secs(10);

/// Where a WebP file's chunks start, and how long the name and the size
/// before each one's contents are.
const RIFF_HEAD: usize = 12;
const CHUNK_HEAD: usize = 8;
/// What says that some of the picture is clear, in the flags that open the
/// `VP8X` chunk.
const CLEAR_FLAG: u8 = 0b1_0000;
/// Where an `ANMF` chunk says how many milliseconds its frame lasts.
const FRAME_LASTS: usize = 12;

/// A picture, and how long an animation shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Frame {
    pub(crate) picture: RgbaImage,
    pub(crate) lasts: Duration,
}

impl Frame {
    /// A picture that does not move.
    pub(crate) fn still(picture: RgbaImage) -> Self {
        Self {
            picture,
            lasts: Duration::ZERO,
        }
    }
}

/// Reads the picture at `path`, the right way up: one frame, or those of
/// an animated WebP, as stickers are, up to the longest WhatsApp takes;
/// never none.
pub(crate) fn open(path: &Path) -> image::ImageResult<Vec<Frame>> {
    let bytes = std::fs::read(path)?;
    if image::guess_format(&bytes)? == ImageFormat::WebP {
        let mut decoder = WebPDecoder::new(Cursor::new(&bytes))?;
        if decoder.has_animation() {
            // Transparent where the sticker draws nothing.
            decoder.set_background_color(Rgba([0, 0, 0, 0]))?;
            let frames = animation(decoder)?;
            if !frames.is_empty() {
                return Ok(frames);
            }
        }
    }
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()?
        .into_decoder()?;
    let turned = decoder.orientation()?;
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(turned);
    Ok(vec![Frame::still(shrunk(&picture, WORKING_SIDE))])
}

fn animation(decoder: WebPDecoder<Cursor<&Vec<u8>>>) -> image::ImageResult<Vec<Frame>> {
    let (mut frames, mut length) = (Vec::new(), Duration::ZERO);
    for frame in decoder.into_frames() {
        let frame = frame?;
        let lasts = Duration::from(frame.delay());
        length += lasts;
        if length > LONGEST && !frames.is_empty() {
            break;
        }
        frames.push(Frame {
            // No bigger than it is sent: there are many.
            picture: shrunk(&frame.into_buffer().into(), SIDE),
            lasts,
        });
    }
    Ok(frames)
}

fn shrunk(picture: &DynamicImage, side: u32) -> RgbaImage {
    if picture.width().max(picture.height()) > side {
        picture.resize(side, side, FilterType::Triangle).to_rgba8()
    } else {
        picture.to_rgba8()
    }
}

/// Why pictures could not be written as WebP.
#[derive(Debug, thiserror::Error)]
#[error("could not encode the picture")]
pub(crate) struct EncodeError;

/// `frames` as a WebP sticker, as good as fits in what WhatsApp takes, or
/// `worse` than that, in hundredths: the same pictures written differently
/// are another sticker.
pub(crate) fn encode(frames: &[Frame], worse: f32) -> Result<Vec<u8>, EncodeError> {
    let mut smallest = Vec::new();
    if let [frame] = frames {
        for quality in QUALITIES {
            smallest = encode_still(&frame.picture, (quality - worse).max(0.0))?;
            if smallest.len() <= MOST_BYTES {
                break;
            }
        }
        return Ok(smallest);
    }
    for (index, (every, quality)) in MOVING_QUALITIES.into_iter().enumerate() {
        let kept = thin(frames, every);
        let quality = (quality - worse).max(0.0);
        let last = index + 1 == MOVING_QUALITIES.len();
        if !last && expected_size(&kept, quality)? > MOST_ANIMATED_BYTES {
            continue;
        }
        smallest = encode_moving(&kept, quality)?;
        if smallest.len() <= MOST_ANIMATED_BYTES {
            break;
        }
    }
    Ok(smallest)
}

/// About how many bytes `frames` take at `quality`, going by a few from
/// their middle: the first is written whole, the others as what changed.
fn expected_size(frames: &[(&Frame, Duration)], quality: f32) -> Result<usize, EncodeError> {
    if frames.len() <= SAMPLE {
        return Ok(0);
    }
    let from = (frames.len() - SAMPLE) / 2;
    let sample = &frames[from..from + SAMPLE];
    let whole = encode_moving(&sample[..1], quality)?.len();
    let changes = encode_moving(sample, quality)?.len().saturating_sub(whole);
    Ok(whole + changes * (frames.len() - 1) / (SAMPLE - 1))
}

/// One of `every` so many `frames`, each lasting as long as those it
/// stands for.
fn thin(frames: &[Frame], every: usize) -> Vec<(&Frame, Duration)> {
    frames
        .chunks(every)
        .filter_map(|chunk| Some((chunk.first()?, chunk.iter().map(|frame| frame.lasts).sum())))
        .collect()
}

fn encode_still(picture: &RgbaImage, quality: f32) -> Result<Vec<u8>, EncodeError> {
    webp::Encoder::from_rgba(picture, picture.width(), picture.height())
        .encode_simple(false, quality)
        .map(|bytes| bytes.to_vec())
        .map_err(|_| EncodeError)
}

fn encode_moving(frames: &[(&Frame, Duration)], quality: f32) -> Result<Vec<u8>, EncodeError> {
    let mut config = webp::WebPConfig::new().map_err(|()| EncodeError)?;
    config.quality = quality;
    let (width, height) = frames.first().ok_or(EncodeError)?.0.picture.dimensions();
    let mut encoder = webp::AnimEncoder::new(width, height, &config);
    let mut starts = Duration::ZERO;
    for (frame, lasts) in frames {
        let at = i32::try_from(starts.as_millis()).map_err(|_| EncodeError)?;
        encoder.add_frame(webp::AnimFrame::from_rgba(
            &frame.picture,
            width,
            height,
            at,
        ));
        starts += *lasts;
    }
    let mut bytes = encoder.try_encode().map_err(|_| EncodeError)?.to_vec();
    let clear = frames
        .iter()
        .any(|(frame, _)| frame.picture.pixels().any(|pixel| pixel[3] < 255));
    mend(&mut bytes, clear, starts);
    Ok(bytes)
}

/// Puts right what libwebp gets wrong about the animation in `bytes`. It
/// says nothing is `clear` when each frame's changes are opaque, though they
/// leave the rest of the picture clear, which then shows black; and it is
/// not told how long the last frame lasts, so that what it says falls short
/// of `length` or goes past it.
fn mend(bytes: &mut [u8], clear: bool, length: Duration) {
    let mut left = u32::try_from(length.as_millis()).unwrap_or(u32::MAX);
    let mut last = None;
    // Each chunk is its name, its size and what it holds, padded to be even.
    let mut at = RIFF_HEAD;
    while let Some(&[a, b, c, d, e, f, g, h]) = bytes.get(at..at + CHUNK_HEAD) {
        let holds = at + CHUNK_HEAD;
        let size = u32::from_le_bytes([e, f, g, h]) as usize;
        match &[a, b, c, d] {
            b"VP8X" if clear => {
                if let Some(flags) = bytes.get_mut(holds) {
                    *flags |= CLEAR_FLAG;
                }
            }
            b"ANMF" => {
                let lasts = holds + FRAME_LASTS;
                let Some(&[low, middle, high]) = bytes.get(lasts..lasts + 3) else {
                    return;
                };
                if let Some((_, before)) = last.replace((lasts, [low, middle, high, 0])) {
                    left = left.saturating_sub(u32::from_le_bytes(before));
                }
            }
            _ => {}
        }
        at = holds + size + size % 2;
    }
    if let Some((lasts, _)) = last {
        bytes[lasts..lasts + 3].copy_from_slice(&left.to_le_bytes()[..3]);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// Nothing compresses it.
    fn noise(mut seed: u32) -> Frame {
        Frame {
            picture: RgbaImage::from_fn(SIDE, SIDE, |_, _| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let [red, green, blue, _] = seed.to_be_bytes();
                Rgba([red, green, blue, 255])
            }),
            lasts: Duration::from_millis(100),
        }
    }

    /// A dot moving over a clear picture, `count` frames of it.
    pub(crate) fn moving_dot(count: u32) -> Vec<Frame> {
        (0..count)
            .map(|index| Frame {
                picture: RgbaImage::from_fn(SIDE, SIDE, |x, y| {
                    if x / 64 == index && y / 64 == 4 {
                        Rgba([255, 0, 0, 255])
                    } else {
                        Rgba([0, 0, 0, 0])
                    }
                }),
                lasts: Duration::from_millis(120),
            })
            .collect()
    }

    fn reopened(bytes: &[u8], name: &str) -> Result<Vec<Frame>, Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, bytes)?;
        let frames = open(&path)?;
        std::fs::remove_file(&path)?;
        Ok(frames)
    }

    #[test]
    fn a_busy_picture_still_fits_what_whatsapp_takes() -> TestResult {
        let bytes = encode(&[noise(7)], 0.0)?;
        assert!(bytes.len() <= MOST_BYTES, "{} bytes", bytes.len());
        let read = image::load_from_memory(&bytes)?;
        assert_eq!((read.width(), read.height()), (SIDE, SIDE));
        Ok(())
    }

    #[test]
    fn an_animation_keeps_its_frames_its_pace_and_what_is_clear() -> TestResult {
        let mut frames = moving_dot(5);
        // Held at the end, as many are.
        frames[4].lasts = Duration::from_millis(900);
        let read = reopened(&encode(&frames, 0.0)?, "natizap-frames-test.webp")?;
        assert_eq!(read.len(), 5);
        for (index, (read, frame)) in read.iter().zip(&frames).enumerate() {
            assert_eq!(read.lasts, frame.lasts, "frame {index}");
            let dot = u32::try_from(index)? * 64 + 32;
            assert!(read.picture.get_pixel(dot, 288)[0] > 200, "frame {index}");
            assert_eq!(read.picture.get_pixel(dot + 64, 288)[3], 0);
        }
        Ok(())
    }

    #[test]
    fn an_animation_too_busy_for_whatsapp_loses_frames_not_time() {
        let frames = [noise(1), noise(2), noise(3), noise(4), noise(5)];
        let thinned = thin(&frames, 2);
        assert_eq!(thinned.len(), 3);
        let length: Duration = thinned.iter().map(|(_, lasts)| *lasts).sum();
        assert_eq!(length, Duration::from_millis(500));
    }

    #[test]
    fn a_long_busy_animation_still_fits_what_whatsapp_takes() -> TestResult {
        let frames: Vec<Frame> = (1..=12).map(noise).collect();
        let bytes = encode(&frames, 0.0)?;
        assert!(bytes.len() <= MOST_ANIMATED_BYTES, "{} bytes", bytes.len());
        let length: Duration = reopened(&bytes, "natizap-frames-busy-test.webp")?
            .iter()
            .map(|frame| frame.lasts)
            .sum();
        assert_eq!(length, Duration::from_millis(1200));
        Ok(())
    }

    #[test]
    fn the_same_picture_written_worse_is_another_sticker() -> TestResult {
        let frames = [noise(7)];
        assert_ne!(encode(&frames, 0.0)?, encode(&frames, 1.0)?);
        Ok(())
    }
}
