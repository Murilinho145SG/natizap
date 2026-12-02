//! A GIF made into the silent MP4 WhatsApp sends GIFs as: phones play
//! GIFs as looping videos, and do not take GIF files as GIFs.

use std::io::Cursor;
use std::path::Path;

use ffmpeg::format::Pixel;
use ffmpeg::software::scaling;
use ffmpeg::util::frame;
use ffmpeg::{Rational, codec};
use ffmpeg_next as ffmpeg;
use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder as _, RgbaImage};

use crate::h264::{FRAME_RATE, H264Encoder, Source};

/// The longest GIF made into a video, in pictures: a minute. Longer ones
/// are cut there, as nobody waits that long for a GIF to loop.
const MOST_PICTURES: u64 = 60 * FRAME_RATE as u64;
/// Browsers draw a GIF picture asking for less than this as if it asked
/// for a tenth of a second, and GIFs are made to look right in them.
const SHORTEST_DELAY_MS: u64 = 20;
/// What browsers draw such a picture for.
const BROWSER_DELAY_MS: u64 = 100;

/// A GIF as a video ready to send.
#[derive(Debug, Clone)]
pub struct GifVideo {
    /// The MP4 file.
    pub mp4: Vec<u8>,
    /// Width of its pictures.
    pub width: u32,
    /// Height of its pictures.
    pub height: u32,
    /// How long it plays, rounded up to a whole second.
    pub seconds: u32,
    /// Its first picture, for the preview sent along.
    pub first: RgbaImage,
}

/// Why a GIF could not be made into a video.
#[derive(Debug, thiserror::Error)]
pub enum GifError {
    /// The GIF could not be decoded.
    #[error("could not read the GIF: {0}")]
    Gif(#[from] image::ImageError),
    /// The GIF has no picture.
    #[error("the GIF is empty")]
    Empty,
    /// The pictures could not be encoded.
    #[error("could not encode the video: {0}")]
    Encode(#[from] openh264::Error),
    /// FFmpeg could not scale the pictures or write the file.
    #[error("{0}")]
    Media(#[from] ffmpeg::Error),
    /// The file could not be written or read back.
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

/// Makes `gif` into a silent H.264 MP4, at most 480 pixels wide or tall,
/// written by way of `scratch`, a file of the caller's that is removed
/// afterwards. Transparent parts come out white, as a phone shows them.
///
/// Blocks while it encodes; run it off the UI thread.
///
/// # Errors
///
/// Fails when the GIF cannot be decoded or has no picture, or the video
/// cannot be encoded or written.
pub fn gif_to_mp4(gif: &[u8], scratch: &Path) -> Result<GifVideo, GifError> {
    ffmpeg::init()?;
    let decoder = GifDecoder::new(Cursor::new(gif))?;
    let mut pictures = decoder.into_frames();
    let Some(first) = pictures.next().transpose()? else {
        return Err(GifError::Empty);
    };
    let (width, height) = first.buffer().dimensions();
    let (out_width, out_height) = fit_even(width, height, Source::Animation.width());
    let mut scaler = scaling::Context::get(
        Pixel::RGBA,
        width,
        height,
        Pixel::YUV420P,
        out_width,
        out_height,
        scaling::Flags::BILINEAR,
    )?;
    let mut encoder = H264Encoder::new(Source::Animation)?;
    let mut units = Vec::new();
    let mut shown_ms = 0;
    let first_picture = on_white(first.buffer());
    let mut yuv = frame::Video::empty();
    for picture in std::iter::once(Ok(first)).chain(pictures) {
        let picture = picture?;
        let (numerator, denominator) = picture.delay().numer_denom_ms();
        let delay = u64::from(numerator) / u64::from(denominator.max(1));
        shown_ms += if delay < SHORTEST_DELAY_MS {
            BROWSER_DELAY_MS
        } else {
            delay
        };
        let due = (shown_ms * u64::from(FRAME_RATE))
            .div_ceil(1000)
            .min(MOST_PICTURES);
        if due <= units.len() as u64 {
            continue;
        }
        scaler.run(&rgba_frame(&on_white(picture.buffer())), &mut yuv)?;
        while (units.len() as u64) < due {
            units.push(encoder.encode(&yuv, units.is_empty())?);
        }
        if due == MOST_PICTURES {
            break;
        }
    }
    let written = mux(&units, out_width, out_height, scratch);
    let mp4 = written.and_then(|()| Ok(std::fs::read(scratch)?));
    let _ = std::fs::remove_file(scratch);
    Ok(GifVideo {
        mp4: mp4?,
        width: out_width,
        height: out_height,
        seconds: u32::try_from((units.len() as u64).div_ceil(u64::from(FRAME_RATE)))
            .unwrap_or(u32::MAX)
            .max(1),
        first: first_picture,
    })
}

/// `width` by `height` shrunk to fit `most` on its longer side, both
/// sides even, as YUV 4:2:0 needs.
fn fit_even(width: u32, height: u32, most: u32) -> (u32, u32) {
    let longer = width.max(height).max(1);
    let scale = |side: u32| {
        let side = if longer > most {
            u32::try_from(u64::from(side) * u64::from(most) / u64::from(longer)).unwrap_or(most)
        } else {
            side
        };
        (side & !1).max(2)
    };
    (scale(width), scale(height))
}

/// `picture` laid over white.
fn on_white(picture: &RgbaImage) -> RgbaImage {
    let mut shown = picture.clone();
    for pixel in shown.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for channel in 0..3 {
            let mixed = (u16::from(pixel[channel]) * alpha + 255 * (255 - alpha)) / 255;
            pixel[channel] = u8::try_from(mixed).unwrap_or(u8::MAX);
        }
        pixel[3] = u8::MAX;
    }
    shown
}

/// `picture` as an FFmpeg frame, row by row into its stride.
fn rgba_frame(picture: &RgbaImage) -> frame::Video {
    let (width, height) = picture.dimensions();
    let mut frame = frame::Video::new(Pixel::RGBA, width, height);
    let stride = frame.stride(0);
    let row = width as usize * 4;
    let data = frame.data_mut(0);
    for (y, source) in picture.as_raw().chunks_exact(row).enumerate() {
        data[y * stride..y * stride + row].copy_from_slice(source);
    }
    frame
}

/// Writes `units`, Annex-B access units at the encoder's frame rate, into
/// an MP4 at `path`. The muxer reads the parameter sets from the first
/// unit, a keyframe, and stores the units as MP4 wants them.
fn mux(units: &[Vec<u8>], width: u32, height: u32, path: &Path) -> Result<(), GifError> {
    let mut output = ffmpeg::format::output(&path)?;
    let mut context = codec::Context::new_with_codec(
        ffmpeg::decoder::find(codec::Id::H264).ok_or(ffmpeg::Error::DecoderNotFound)?,
    )
    .encoder()
    .video()?;
    context.set_width(width);
    context.set_height(height);
    context.set_format(Pixel::YUV420P);
    let rate = Rational::new(1, i32::try_from(FRAME_RATE).unwrap_or(15));
    context.set_time_base(rate);
    {
        let mut stream = output.add_stream(None::<ffmpeg::Codec>)?;
        stream.set_parameters(&context);
        stream.set_time_base(rate);
    }
    let mut options = ffmpeg::Dictionary::new();
    // The index first, so a phone can start playing before all arrived.
    options.set("movflags", "+faststart");
    output.write_header_with(options)?;
    let stored = output.stream(0).map_or(rate, |stream| stream.time_base());
    for (index, unit) in units.iter().enumerate() {
        if unit.is_empty() {
            continue;
        }
        let at = i64::try_from(index).unwrap_or(i64::MAX);
        let mut packet = ffmpeg::Packet::copy(unit);
        packet.set_stream(0);
        packet.set_pts(Some(at));
        packet.set_dts(Some(at));
        packet.set_duration(1);
        if is_keyframe(unit) {
            packet.set_flags(codec::packet::Flags::KEY);
        }
        packet.rescale_ts(rate, stored);
        packet.write_interleaved(&mut output)?;
    }
    output.write_trailer()?;
    Ok(())
}

/// Whether the Annex-B access unit `unit` holds an IDR picture.
fn is_keyframe(unit: &[u8]) -> bool {
    unit.windows(4)
        .any(|window| window[..3] == [0, 0, 1] && window[3] & 0x1f == 5)
}

#[cfg(test)]
mod tests {
    use image::codecs::gif::GifEncoder;
    use image::{Delay, Frame, Rgba};

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn gif(pictures: u8, delay_ms: u32) -> Result<Vec<u8>, image::ImageError> {
        let mut bytes = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut bytes);
            encoder.encode_frames((0..pictures).map(|index| {
                Frame::from_parts(
                    RgbaImage::from_pixel(101, 61, Rgba([index.wrapping_mul(40), 90, 200, 255])),
                    0,
                    0,
                    Delay::from_numer_denom_ms(delay_ms, 1),
                )
            }))?;
        }
        Ok(bytes)
    }

    #[test]
    fn makes_a_gif_into_a_video_phones_play() -> TestResult {
        let scratch = std::env::temp_dir().join(format!("natizap-gif-{}.mp4", std::process::id()));
        let video = gif_to_mp4(&gif(6, 500)?, &scratch)?;
        assert_eq!((video.width, video.height), (100, 60));
        assert_eq!(video.seconds, 3);
        assert_eq!(&video.mp4[4..8], b"ftyp");
        assert!(!scratch.exists());
        let played = std::env::temp_dir().join(format!("natizap-gif-{}-b.mp4", std::process::id()));
        std::fs::write(&played, &video.mp4)?;
        let found = crate::probe(&played)?;
        std::fs::remove_file(&played)?;
        assert_eq!((found.width, found.height), (Some(100), Some(60)));
        Ok(())
    }

    #[test]
    fn shrinks_large_gifs_to_even_sides() {
        assert_eq!(fit_even(1000, 500, 480), (480, 240));
        assert_eq!(fit_even(301, 777, 480), (184, 480));
        assert_eq!(fit_even(1, 1, 480), (2, 2));
    }

    #[test]
    fn draws_transparent_parts_white() {
        let clear = RgbaImage::from_pixel(1, 1, Rgba([0, 0, 0, 0]));
        assert_eq!(
            on_white(&clear).get_pixel(0, 0),
            &Rgba([255, 255, 255, 255])
        );
    }
}
