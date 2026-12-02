//! Which OpenStreetMap tiles a map card needs, and where each lands: the
//! Web Mercator arithmetic every slippy map shares.

use std::f64::consts::PI;

/// Pixels on a side of one tile.
pub(super) const TILE: u32 = 256;

/// How far north or south Web Mercator goes before the map ends.
const LATITUDE_LIMIT: f64 = 85.051_128_78;

/// One tile of the map: its zoom and its column and row there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Tile {
    pub(super) zoom: u8,
    pub(super) x: u32,
    pub(super) y: u32,
}

/// A tile and where its top-left corner falls in the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Placed {
    pub(super) tile: Tile,
    pub(super) left: i64,
    pub(super) top: i64,
}

/// The tiles covering a `width` × `height` picture centred on a point at
/// `zoom`, each with where it goes. Columns wrap around the date line;
/// rows past the poles are left out, the picture's background showing.
pub(super) fn tiles_around(
    latitude: f64,
    longitude: f64,
    zoom: u8,
    width: u32,
    height: u32,
) -> Vec<Placed> {
    let (x, y) = world_pixel(latitude, longitude, zoom);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a world pixel at zoom 16 is under 2^25, well inside i64"
    )]
    let (x, y) = (x.round() as i64, y.round() as i64);
    let left = x - i64::from(width / 2);
    let top = y - i64::from(height / 2);
    let tile = i64::from(TILE);
    let count = 1_i64 << zoom;
    let columns = left.div_euclid(tile)..=(left + i64::from(width) - 1).div_euclid(tile);
    let rows = top.div_euclid(tile)..=(top + i64::from(height) - 1).div_euclid(tile);
    let mut placed = Vec::new();
    for row in rows.filter(|row| (0..count).contains(row)) {
        for column in columns.clone() {
            placed.push(Placed {
                tile: Tile {
                    zoom,
                    x: u32::try_from(column.rem_euclid(count)).unwrap_or_default(),
                    y: u32::try_from(row).unwrap_or_default(),
                },
                left: column * tile - left,
                top: row * tile - top,
            });
        }
    }
    placed
}

/// Where a point falls on the whole world's map at `zoom`, in pixels from
/// its top-left corner.
fn world_pixel(latitude: f64, longitude: f64, zoom: u8) -> (f64, f64) {
    let size = f64::from(TILE) * f64::from(1_u32 << zoom);
    let latitude = latitude.clamp(-LATITUDE_LIMIT, LATITUDE_LIMIT).to_radians();
    let x = (longitude + 180.0) / 360.0 * size;
    let y = (1.0 - latitude.tan().asinh() / PI) / 2.0 * size;
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the test's pixels are positive and small"
    )]
    fn finds_the_tile_a_well_known_place_is_in() {
        // MASP, São Paulo, at zoom 16: tile 24274/37183.
        let (x, y) = world_pixel(-23.561_414, -46.655_881, 16);
        assert_eq!((x as u32 / TILE, y as u32 / TILE), (24274, 37183));
        // Null Island sits where the four middle tiles meet.
        assert_eq!(world_pixel(0.0, 0.0, 1), (256.0, 256.0));
    }

    #[test]
    fn covers_the_whole_picture_centred_on_the_point() {
        let placed = tiles_around(-23.561_414, -46.655_881, 16, 480, 260);
        // Every pixel of the picture is under one tile.
        for (px, py) in [(0, 0), (479, 0), (0, 259), (479, 259), (240, 130)] {
            let under = placed.iter().filter(|placed| {
                (placed.left..placed.left + 256).contains(&px)
                    && (placed.top..placed.top + 256).contains(&py)
            });
            assert_eq!(under.count(), 1, "pixel {px},{py}");
        }
        assert!(placed.len() <= 6);
        // The point itself, in the middle, is on the tile it belongs to.
        let middle = placed.iter().find(|placed| {
            (placed.left..placed.left + 256).contains(&240)
                && (placed.top..placed.top + 256).contains(&130)
        });
        assert_eq!(
            middle.map(|middle| (middle.tile.x, middle.tile.y)),
            Some((24274, 37183))
        );
    }

    #[test]
    fn wraps_around_the_date_line_and_stops_at_the_poles() {
        let placed = tiles_around(0.0, 179.999, 2, 480, 260);
        let columns: Vec<u32> = placed.iter().map(|placed| placed.tile.x).collect();
        assert!(columns.contains(&3) && columns.contains(&0));
        let north = tiles_around(89.9, 0.0, 3, 480, 260);
        assert!(north.iter().all(|placed| placed.tile.y < 8));
        assert!(north.iter().all(|placed| placed.top >= 0));
    }
}
