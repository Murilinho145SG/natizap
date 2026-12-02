//! The map a shared location is drawn on: OpenStreetMap tiles, fetched
//! the first time a place is seen and kept on disk, put together into one
//! picture per place.
//!
//! OpenStreetMap's tile policy asks for a User-Agent naming the app, for
//! tiles to be cached rather than fetched again, and for no fetching
//! ahead: each card fetches only its own few tiles, one after another.

mod card;
mod view_box;

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{App, Asset};
use image::{Rgba, RgbaImage};

pub(crate) use card::map_card;
use view_box::{TILE, Tile, tiles_around};

/// How far in the map is drawn: streets and their names, as the phone
/// shows a place.
const ZOOM: u8 = 16;

/// The picture's size in the tiles' own pixels: twice the card's, so the
/// map stays sharp on high-density screens.
const WIDTH: u32 = 2 * card::WIDTH as u32;
const HEIGHT: u32 = 2 * card::HEIGHT as u32;

/// What OpenStreetMap is told is asking, as its tile policy requires.
const USER_AGENT: &str = concat!(
    "natizap/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/Murilinho145SG/natizap)"
);

/// A place's map, asked for by where it is and the folder maps are kept
/// in.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct MapRequest {
    pub(crate) folder: Arc<Path>,
    pub(crate) latitude_e7: i32,
    pub(crate) longitude_e7: i32,
}

/// Loads a place's map: the picture made earlier, or made now from the
/// tiles, fetched when not kept yet. `None` when it cannot be had, such as
/// offline; the card then keeps showing the sender's own small map.
pub(crate) enum MapPicture {}

impl Asset for MapPicture {
    type Source = MapRequest;
    type Output = Option<Arc<Path>>;

    #[expect(
        clippy::manual_async_fn,
        reason = "an `async fn` would hold on to the `App`, and the map is drawn on another thread"
    )]
    fn load(
        request: MapRequest,
        _: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        async move {
            match picture(&request) {
                Ok(path) => Some(path.into()),
                Err(error) => {
                    tracing::warn!(%error, "could not draw a place's map");
                    None
                }
            }
        }
    }
}

/// The map picture of `request`, made if it is not there yet.
fn picture(request: &MapRequest) -> Result<PathBuf, MapError> {
    let path = request.folder.join(format!(
        "{ZOOM}_{}_{}.png",
        request.latitude_e7, request.longitude_e7
    ));
    if path.exists() {
        return Ok(path);
    }
    let latitude = f64::from(request.latitude_e7) / 1e7;
    let longitude = f64::from(request.longitude_e7) / 1e7;
    // Where the map has no tiles (past the poles) a neutral grey shows,
    // close to the land colour of OpenStreetMap's own style.
    let mut canvas = RgbaImage::from_pixel(WIDTH, HEIGHT, Rgba([0xe5, 0xe3, 0xdf, 0xff]));
    for placed in tiles_around(latitude, longitude, ZOOM, WIDTH, HEIGHT) {
        let bytes = tile(&request.folder, placed.tile)?;
        let tile = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)?;
        image::imageops::overlay(&mut canvas, &tile.to_rgba8(), placed.left, placed.top);
    }
    fs::create_dir_all(&request.folder)?;
    // Written whole before taking its name, so a half picture is never
    // read.
    let partial = path.with_extension("part");
    canvas.save_with_format(&partial, image::ImageFormat::Png)?;
    fs::rename(&partial, &path)?;
    Ok(path)
}

/// The PNG of `tile`: the copy kept in `folder`, or fetched and kept.
fn tile(folder: &Path, tile: Tile) -> Result<Vec<u8>, MapError> {
    let kept = folder
        .join("tiles")
        .join(tile.zoom.to_string())
        .join(tile.x.to_string())
        .join(format!("{}.png", tile.y));
    if let Ok(bytes) = fs::read(&kept) {
        return Ok(bytes);
    }
    let url = format!(
        "https://tile.openstreetmap.org/{}/{}/{}.png",
        tile.zoom, tile.x, tile.y
    );
    let bytes = ureq::get(&url)
        .header("User-Agent", USER_AGENT)
        .config()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .call()?
        .body_mut()
        .with_config()
        .limit(u64::from(TILE) * u64::from(TILE) * 4)
        .read_to_vec()?;
    if let Some(parent) = kept.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&kept, &bytes)?;
    Ok(bytes)
}

/// Why a place's map could not be drawn.
#[derive(Debug, thiserror::Error)]
enum MapError {
    #[error("could not fetch a map tile: {0}")]
    Fetch(#[from] ureq::Error),
    #[error("could not read a map tile: {0}")]
    Picture(#[from] image::ImageError),
    #[error("could not keep a map tile: {0}")]
    Disk(#[from] std::io::Error),
}
