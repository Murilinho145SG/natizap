//! Pictures drawn from files, decoded at the size they are drawn at and let
//! go once off screen. Left to itself, GPUI decodes every picture whole and
//! keeps it for the rest of the run: a chat's photos alone grew natizap by
//! hundreds of megabytes, a 1200×1600 photo taking 7.7 MB to fill a bubble
//! a few hundred pixels wide.
//!
//! Wrap what draws pictures in [`pictures`] with the [`PictureSize`] they
//! are drawn at; `img` inside it then goes through the matching cache.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyImageCache, App, AppContext as _, Entity, EntityId, Global, ImageCache, ImageCacheError,
    ImageCacheProvider, RenderImage, Resource, Task, WeakEntity, Window, hash,
};
use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::imageops::FilterType;
use image::{AnimationDecoder, DynamicImage, Frame, ImageFormat, RgbaImage};
use smallvec::{SmallVec, smallvec};

/// How big pictures are drawn, which sets how big they are decoded and
/// how much of them is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PictureSize {
    /// Avatars: a few dozen pixels.
    Avatar,
    /// Stickers, in a bubble or the picker.
    Sticker,
    /// Photos in the chat, in grids and in panels.
    Inline,
    /// One picture over the window: the carousel, a status, a profile
    /// photo opened.
    Full,
}

impl PictureSize {
    /// The longest side a picture is decoded at: twice the most it is
    /// drawn at, for sharp pictures on a high-density screen.
    fn side(self) -> u32 {
        match self {
            Self::Avatar => 192,
            Self::Sticker => 384,
            Self::Inline => 768,
            Self::Full => 3072,
        }
    }

    /// How much decoded pixels the cache keeps once they are off screen.
    fn budget(self) -> usize {
        const MB: usize = 1 << 20;
        match self {
            Self::Avatar => 6 * MB,
            Self::Sticker => 12 * MB,
            Self::Inline => 16 * MB,
            Self::Full => 24 * MB,
        }
    }
}

/// Draws the `img` elements inside it through the cache for pictures of
/// `size`.
#[must_use]
pub fn pictures(size: PictureSize) -> gpui::ImageCacheElement {
    gpui::image_cache(Provider(size))
}

struct Provider(PictureSize);

impl ImageCacheProvider for Provider {
    fn provide(&mut self, _: &mut Window, cx: &mut App) -> AnyImageCache {
        if !cx.has_global::<Caches>() {
            let caches = Caches::new(cx);
            cx.set_global(caches);
        }
        cx.global::<Caches>().of(self.0).into()
    }
}

/// One cache per size, made on first use.
struct Caches(HashMap<PictureSize, Entity<Pictures>>);

impl Global for Caches {}

impl Caches {
    fn new(cx: &mut App) -> Self {
        let sizes = [
            PictureSize::Avatar,
            PictureSize::Sticker,
            PictureSize::Inline,
            PictureSize::Full,
        ];
        Self(
            sizes
                .into_iter()
                .map(|size| (size, cx.new(|cx| Pictures::new(size, cx.weak_entity()))))
                .collect(),
        )
    }

    #[expect(
        clippy::expect_used,
        reason = "every size gets its cache when the caches are made"
    )]
    fn of(&self, size: PictureSize) -> Entity<Pictures> {
        self.0.get(&size).cloned().expect("a cache for every size")
    }
}

/// A picture this long off screen may be let go.
const AWAY: Duration = Duration::from_secs(2);

/// The pictures of one size: decoded, decoding, or failed.
struct Pictures {
    size: PictureSize,
    this: WeakEntity<Self>,
    held: HashMap<u64, Held>,
}

struct Held {
    state: State,
    used: Instant,
}

enum State {
    /// Decoding; the views drawing it are redrawn once it is ready.
    Decoding {
        waiting: Vec<EntityId>,
        _task: Task<()>,
    },
    Done(Result<Arc<RenderImage>, ImageCacheError>),
}

impl Pictures {
    fn new(size: PictureSize, this: WeakEntity<Self>) -> Self {
        Self {
            size,
            this,
            held: HashMap::new(),
        }
    }

    fn decode(&self, key: u64, resource: &Resource, cx: &mut App) -> Task<()> {
        let side = self.size.side();
        let bytes = match resource {
            Resource::Path(path) => {
                let path = path.clone();
                cx.background_spawn(async move { std::fs::read(path.as_ref()) })
            }
            Resource::Embedded(path) => {
                let found = cx.asset_source().load(path).ok().flatten();
                Task::ready(found.map(|bytes| bytes.to_vec()).ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::NotFound, "no such embedded picture")
                }))
            }
            Resource::Uri(_) => Task::ready(Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "pictures are read from this computer only",
            ))),
        };
        let this = self.this.clone();
        cx.spawn(async move |cx| {
            let decoded = match bytes.await {
                Ok(bytes) => {
                    cx.background_spawn(async move { decode(&bytes, side) })
                        .await
                }
                Err(error) => Err(error.into()),
            };
            let _ = this.update(cx, |pictures, cx| pictures.finish(key, decoded, cx));
        })
    }

    fn finish(
        &mut self,
        key: u64,
        decoded: Result<Arc<RenderImage>, ImageCacheError>,
        cx: &mut App,
    ) {
        let Some(held) = self.held.get_mut(&key) else {
            return;
        };
        if let State::Decoding { waiting, .. } = &held.state {
            for view in waiting {
                cx.notify(*view);
            }
        }
        held.state = State::Done(decoded);
        self.trim(None, cx);
    }

    /// Lets go of the pictures longest off screen while the cache holds
    /// more than its budget.
    fn trim(&mut self, mut window: Option<&mut Window>, cx: &mut App) {
        let mut sizes: Vec<(u64, Instant, usize)> = self
            .held
            .iter()
            .filter_map(|(key, held)| match &held.state {
                State::Done(Ok(image)) => Some((*key, held.used, bytes_of(image))),
                _ => None,
            })
            .collect();
        let mut total: usize = sizes.iter().map(|(_, _, bytes)| bytes).sum();
        if total <= self.size.budget() {
            return;
        }
        sizes.sort_by_key(|(_, used, _)| *used);
        let now = Instant::now();
        for (key, used, bytes) in sizes {
            if total <= self.size.budget() || now.duration_since(used) < AWAY {
                break;
            }
            if let Some(Held {
                state: State::Done(Ok(image)),
                ..
            }) = self.held.remove(&key)
            {
                cx.drop_image(image, window.as_deref_mut());
                total -= bytes;
            }
        }
    }
}

impl ImageCache for Pictures {
    fn load(
        &mut self,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let key = hash(resource);
        let now = Instant::now();
        if let Some(held) = self.held.get_mut(&key) {
            held.used = now;
            return match &mut held.state {
                State::Done(done) => Some(done.clone()),
                State::Decoding { waiting, .. } => {
                    let view = window.current_view();
                    if !waiting.contains(&view) {
                        waiting.push(view);
                    }
                    None
                }
            };
        }
        let task = self.decode(key, resource, cx);
        self.held.insert(
            key,
            Held {
                state: State::Decoding {
                    waiting: vec![window.current_view()],
                    _task: task,
                },
                used: now,
            },
        );
        self.trim(Some(window), cx);
        None
    }
}

/// How many bytes `image`'s frames take.
fn bytes_of(image: &RenderImage) -> usize {
    (0..image.frame_count())
        .map(|frame| {
            let size = image.size(frame);
            usize::try_from(size.width.0 * size.height.0 * 4).unwrap_or(usize::MAX)
        })
        .sum()
}

/// `bytes` as GPUI draws a picture, no side longer than `side`: animated
/// GIF and WebP pictures keep every frame.
fn decode(bytes: &[u8], side: u32) -> Result<Arc<RenderImage>, ImageCacheError> {
    let format = image::guess_format(bytes)?;
    let frames = match format {
        ImageFormat::Gif => animated(GifDecoder::new(Cursor::new(bytes))?, side)?,
        ImageFormat::WebP => {
            let mut decoder = WebPDecoder::new(Cursor::new(bytes))?;
            if decoder.has_animation() {
                // Transparent where the sticker draws nothing, as GPUI does.
                decoder.set_background_color(image::Rgba([0, 0, 0, 0]))?;
                animated(decoder, side)?
            } else {
                still(decoder, side)?
            }
        }
        _ => still(
            image::ImageReader::with_format(Cursor::new(bytes), format).into_decoder()?,
            side,
        )?,
    };
    Ok(Arc::new(RenderImage::new(frames)))
}

fn still(
    mut decoder: impl image::ImageDecoder,
    side: u32,
) -> Result<SmallVec<[Frame; 1]>, ImageCacheError> {
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    if image.width().max(image.height()) > side {
        image = image.resize(side, side, FilterType::Triangle);
    }
    Ok(smallvec![Frame::new(bgra(image.into_rgba8()))])
}

fn animated<'a>(
    decoder: impl AnimationDecoder<'a>,
    side: u32,
) -> Result<SmallVec<[Frame; 1]>, ImageCacheError> {
    decoder
        .into_frames()
        .map(|frame| {
            let frame = frame?;
            let delay = frame.delay();
            let mut buffer = frame.into_buffer();
            let (width, height) = buffer.dimensions();
            if width.max(height) > side {
                let scale = f64::from(side) / f64::from(width.max(height));
                buffer = image::imageops::resize(
                    &buffer,
                    scaled(width, scale),
                    scaled(height, scale),
                    FilterType::Triangle,
                );
            }
            Ok(Frame::from_parts(bgra(buffer), 0, 0, delay))
        })
        .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a side scaled down stays within u32 and above zero"
)]
fn scaled(length: u32, scale: f64) -> u32 {
    ((f64::from(length) * scale).round() as u32).max(1)
}

/// GPUI draws pixels blue first.
fn bgra(mut image: RgbaImage) -> RgbaImage {
    for pixel in image.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]))
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap_or_default();
        bytes
    }

    #[test]
    fn a_big_picture_is_decoded_no_bigger_than_its_size_keeping_its_shape() {
        let image = decode(&png(1200, 1600), PictureSize::Inline.side());
        let size = image.map(|image| image.size(0)).ok();
        assert_eq!(
            size.map(|size| (size.width.0, size.height.0)),
            Some((576, 768))
        );
    }

    #[test]
    fn a_small_picture_keeps_its_size_and_turns_blue_first() {
        let image = decode(&png(40, 30), PictureSize::Inline.side());
        let image = image.ok();
        let size = image.as_ref().map(|image| image.size(0));
        assert_eq!(
            size.map(|size| (size.width.0, size.height.0)),
            Some((40, 30))
        );
        let first = image
            .as_ref()
            .and_then(|image| image.as_bytes(0))
            .map(|bytes| bytes[..4].to_vec());
        assert_eq!(first, Some(vec![30, 20, 10, 255]));
    }

    #[test]
    fn what_is_not_a_picture_fails() {
        assert!(decode(b"not a picture", 768).is_err());
    }
}
