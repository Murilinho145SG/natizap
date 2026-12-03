//! How an album's pictures share its bubble: a mosaic shaped by how many
//! there are, as the phone lays them out.

/// How wide an album is.
pub(super) const WIDTH: f32 = 298.0;
/// The room between an album's pictures.
const GAP: f32 = 2.0;
/// An album shows this many pictures; the last one counts the rest.
pub(super) const SHOWN: usize = 4;

/// Where one picture of an album sits, from the album's top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Tile {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
    pub(super) height: f32,
}

impl Tile {
    /// Whether the tile reaches the album's left edge.
    pub(super) fn left(&self) -> bool {
        self.x <= 0.0
    }

    /// Whether the tile reaches the album's right edge.
    pub(super) fn right(&self) -> bool {
        self.x + self.width >= WIDTH
    }

    /// Whether the tile reaches the album's top.
    pub(super) fn top(&self) -> bool {
        self.y <= 0.0
    }

    /// Whether the tile reaches the album's foot, `height` down.
    pub(super) fn bottom(&self, height: f32) -> bool {
        self.y + self.height >= height
    }
}

/// The album's height and where its first `count` pictures go, up to
/// [`SHOWN`]: two side by side, three with the first one large, four or
/// more in a grid of two by two.
pub(super) fn mosaic(count: usize) -> (f32, Vec<Tile>) {
    let half = (WIDTH - GAP) / 2.0;
    let tile = |x: f32, y: f32, width: f32, height: f32| Tile {
        x,
        y,
        width,
        height,
    };
    match count {
        0 | 1 => (WIDTH, vec![tile(0.0, 0.0, WIDTH, WIDTH)]),
        2 => {
            let height = 196.0;
            (
                height,
                vec![
                    tile(0.0, 0.0, half, height),
                    tile(half + GAP, 0.0, half, height),
                ],
            )
        }
        3 => {
            let (height, large) = (240.0, 178.0);
            let small = WIDTH - large - GAP;
            let row = (height - GAP) / 2.0;
            (
                height,
                vec![
                    tile(0.0, 0.0, large, height),
                    tile(large + GAP, 0.0, small, row),
                    tile(large + GAP, row + GAP, small, row),
                ],
            )
        }
        _ => (
            WIDTH,
            vec![
                tile(0.0, 0.0, half, half),
                tile(half + GAP, 0.0, half, half),
                tile(0.0, half + GAP, half, half),
                tile(half + GAP, half + GAP, half, half),
            ],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{GAP, SHOWN, WIDTH, mosaic};

    #[test]
    fn shows_each_picture_up_to_four() {
        for count in 1..=9 {
            assert_eq!(mosaic(count).1.len(), count.min(SHOWN), "{count} pictures");
        }
    }

    #[test]
    fn fills_the_album_without_overlapping() {
        for count in 1..=SHOWN {
            let (height, tiles) = mosaic(count);
            for tile in &tiles {
                assert!(tile.x >= 0.0 && tile.x + tile.width <= WIDTH + 0.01);
                assert!(tile.y >= 0.0 && tile.y + tile.height <= height + 0.01);
            }
            for (i, a) in tiles.iter().enumerate() {
                for b in &tiles[i + 1..] {
                    let apart = a.x + a.width + GAP <= b.x + 0.01
                        || b.x + b.width + GAP <= a.x + 0.01
                        || a.y + a.height + GAP <= b.y + 0.01
                        || b.y + b.height + GAP <= a.y + 0.01;
                    assert!(apart, "{count} pictures: {a:?} and {b:?} touch");
                }
            }
            let covered: f32 = tiles.iter().map(|tile| tile.width * tile.height).sum();
            assert!(
                covered > 0.97 * WIDTH * height,
                "{count} pictures leave holes"
            );
        }
    }

    #[test]
    fn makes_the_first_of_three_the_large_one() {
        let (_, tiles) = mosaic(3);
        assert!(tiles[0].width > tiles[1].width);
        assert!(tiles[0].height > tiles[1].height);
    }
}
