//! Writing H.264 pictures, and sound when there is some, into the MP4 file
//! WhatsApp sends videos as.

use std::path::Path;

use ffmpeg::format::Pixel;
use ffmpeg::util::frame;
use ffmpeg::{ChannelLayout, Rational, codec, format};
use ffmpeg_next as ffmpeg;

use crate::h264::FRAME_RATE;

/// The rate sound is written at: AAC's usual, which every phone plays.
pub(crate) const SOUND_RATE: u32 = 44_100;
/// [`SOUND_RATE`] as FFmpeg takes it.
const SOUND_RATE_I32: i32 = 44_100;

/// Writes `units`, Annex-B access units at [`FRAME_RATE`], into an MP4 at
/// `path`, with `sound`, mono samples at [`SOUND_RATE`], as AAC beside
/// them when given. The muxer reads the parameter sets from the first
/// unit, a keyframe, and stores the units as MP4 wants them.
///
/// # Errors
///
/// Fails when FFmpeg cannot encode the sound or write the file.
pub(crate) fn write(
    units: &[Vec<u8>],
    (width, height): (u32, u32),
    sound: Option<&[f32]>,
    path: &Path,
) -> Result<(), ffmpeg::Error> {
    ffmpeg::init()?;
    let mut output = format::output_as(&path, "mp4")?;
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
    let mut encoder = match sound {
        Some(_) => Some(sound_encoder(&mut output)?),
        None => None,
    };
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
    if let (Some(encoder), Some(samples)) = (encoder.as_mut(), sound) {
        write_sound(encoder, samples, &mut output)?;
    }
    output.write_trailer()
}

/// An AAC encoder for mono sound, its stream added to `output` as the
/// second.
fn sound_encoder(
    output: &mut format::context::Output,
) -> Result<ffmpeg::encoder::Audio, ffmpeg::Error> {
    let codec = ffmpeg::encoder::find(codec::Id::AAC).ok_or(ffmpeg::Error::EncoderNotFound)?;
    let global = output
        .format()
        .flags()
        .contains(format::flag::Flags::GLOBAL_HEADER);
    let mut stream = output.add_stream(codec)?;
    let mut encoder = codec::context::Context::new_with_codec(codec)
        .encoder()
        .audio()?;
    encoder.set_rate(SOUND_RATE_I32);
    encoder.set_channel_layout(ChannelLayout::MONO);
    encoder.set_format(format::Sample::F32(format::sample::Type::Planar));
    encoder.set_bit_rate(64_000);
    encoder.set_time_base((1, SOUND_RATE_I32));
    if global {
        encoder.set_flags(codec::Flags::GLOBAL_HEADER);
    }
    let encoder = encoder.open_as(codec)?;
    stream.set_parameters(&encoder);
    stream.set_time_base((1, SOUND_RATE_I32));
    Ok(encoder)
}

/// Encodes `samples` and writes them to the second stream of `output`.
fn write_sound(
    encoder: &mut ffmpeg::encoder::Audio,
    samples: &[f32],
    output: &mut format::context::Output,
) -> Result<(), ffmpeg::Error> {
    let stored = output
        .stream(1)
        .map_or(encoder.time_base(), |stream| stream.time_base());
    let frame_size = usize::try_from(encoder.frame_size()).unwrap_or(1024).max(1);
    let mut pts = 0_i64;
    for chunk in samples.chunks(frame_size) {
        let mut audio = frame::Audio::new(
            format::Sample::F32(format::sample::Type::Planar),
            frame_size,
            ChannelLayout::MONO,
        );
        audio.set_rate(SOUND_RATE);
        audio.set_pts(Some(pts));
        let plane = audio.plane_mut::<f32>(0);
        plane[..chunk.len()].copy_from_slice(chunk);
        plane[chunk.len()..].fill(0.0);
        pts += i64::try_from(frame_size).unwrap_or(i64::MAX);
        encoder.send_frame(&audio)?;
        drain(encoder, output, stored)?;
    }
    encoder.send_eof()?;
    drain(encoder, output, stored)
}

fn drain(
    encoder: &mut ffmpeg::encoder::Audio,
    output: &mut format::context::Output,
    stored: Rational,
) -> Result<(), ffmpeg::Error> {
    let mut packet = ffmpeg::Packet::empty();
    while encoder.receive_packet(&mut packet).is_ok() {
        packet.set_stream(1);
        packet.rescale_ts(encoder.time_base(), stored);
        packet.write_interleaved(output)?;
    }
    Ok(())
}

/// Whether the Annex-B access unit `unit` holds an IDR picture.
fn is_keyframe(unit: &[u8]) -> bool {
    unit.windows(4)
        .any(|window| window[..3] == [0, 0, 1] && window[3] & 0x1f == 5)
}
