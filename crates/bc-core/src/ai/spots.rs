//! Spot grid: the 26x26 cell graph the AI reasons over.
//!
//! A spot maps to a tank position on an 8 px lattice; index 0 of either axis
//! lies half a cell outside the field, so on-field tank positions use rows
//! and columns 1..=25.

use crate::constants::TANK_SIZE;
use crate::entities::Bullet;
use crate::map::TerrainMap;
use crate::physics::geometry::js_round;
use crate::physics::rect::Rect;
use crate::types::Point;

/// Number of spots per axis.
pub const N: usize = 26;

/// Threshold used when testing a spot's 16x16 rectangle against terrain.
pub const PASS_THRESHOLD: f64 = -0.01;

/// One cell of the AI grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    /// Flat index `row * N + col`.
    pub t: usize,
    /// Whether a tank fits on this cell.
    pub can_pass: bool,
}

/// Row of a spot index.
pub fn get_row(t: usize) -> usize {
    t / N
}

/// Column of a spot index.
pub fn get_col(t: usize) -> usize {
    t % N
}

/// Adjacent index to the left, or `None` at the grid edge.
pub fn left(t: usize) -> Option<usize> {
    if get_col(t) == 0 {
        None
    } else {
        Some(t - 1)
    }
}

/// Adjacent index to the right, or `None` at the grid edge.
pub fn right(t: usize) -> Option<usize> {
    if get_col(t) == N - 1 {
        None
    } else {
        Some(t + 1)
    }
}

/// Adjacent index above, or `None` at the grid edge.
pub fn up(t: usize) -> Option<usize> {
    if get_row(t) == 0 {
        None
    } else {
        Some(t - N)
    }
}

/// Adjacent index below, or `None` at the grid edge.
pub fn down(t: usize) -> Option<usize> {
    if get_row(t) == N - 1 {
        None
    } else {
        Some(t + N)
    }
}

/// Neighbour expansion order of every graph search: left, right, up, down.
pub const DIRS: [fn(usize) -> Option<usize>; 4] = [left, right, up, down];

/// Bounded 8-neighbourhood in fixed order.
///
/// The order is up, up-left, left, down-left, down, down-right, right,
/// up-right; out-of-grid neighbours are dropped.
pub fn around(t: usize) -> Vec<usize> {
    let row = get_row(t) as i32;
    let col = get_col(t) as i32;
    let offsets = [
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
    ];
    let mut result = Vec::with_capacity(8);
    for (row_offset, col_offset) in offsets {
        let neighbour_row = row + row_offset;
        let neighbour_col = col + col_offset;
        if (0..N as i32).contains(&neighbour_row) && (0..N as i32).contains(&neighbour_col) {
            result.push(neighbour_row as usize * N + neighbour_col as usize);
        }
    }
    result
}

/// Top-left tank position of a spot.
///
/// Columns and rows map to `index * 8 - 8`, so index 0 is at -8 px.
pub fn spot_to_tank_pos(t: usize) -> Point {
    Point {
        x: get_col(t) as f64 * 8.0 - 8.0,
        y: get_row(t) as f64 * 8.0 - 8.0,
    }
}

/// Spot containing a tank top-left position, both axes rounded.
///
/// The rounding follows the JavaScript rule (ties towards positive
/// infinity). Coordinates outside the field are not supported.
pub fn get_tank_spot(point: Point) -> usize {
    let col = js_round((point.x + 8.0) / 8.0);
    let row = js_round((point.y + 8.0) / 8.0);
    row as usize * N + col as usize
}

/// Spot of a bullet with the asymmetric reference rule.
///
/// The column is floored from `(x + 1) / 8` while the row is rounded from
/// `(y + 1) / 8`. No engine caller uses it today.
pub fn get_bullet_spot(bullet: &Bullet) -> usize {
    let col = ((bullet.x + 1.0) / 8.0).floor();
    let row = js_round((bullet.y + 1.0) / 8.0);
    row as usize * N + col as usize
}

/// The 16x16 tank rectangle standing on a spot.
fn tank_rect(t: usize) -> Rect {
    let position = spot_to_tank_pos(t);
    Rect::new(position.x, position.y, TANK_SIZE, TANK_SIZE)
}

/// Builds the passability graph of one terrain.
///
/// Row 0 and column 0 are always impassable. Every other spot is blocked by
/// brick, steel or river in that short-circuit order; the eagle, tanks,
/// forest and snow are ignored. The result is a pure function of the
/// terrain, cached by the caller and rebuilt when the terrain version
/// changes.
pub fn build_spots(terrain: &TerrainMap) -> Vec<Spot> {
    let mut spots = Vec::with_capacity(N * N);
    for row in 0..N {
        for col in 0..N {
            let t = row * N + col;
            let can_pass = if row == 0 || col == 0 {
                false
            } else {
                let rect = tank_rect(t);
                !(terrain.collide_brick(rect, PASS_THRESHOLD)
                    || terrain.collide_steel(rect, PASS_THRESHOLD)
                    || terrain.collide_river(rect, PASS_THRESHOLD))
            };
            spots.push(Spot { t, can_pass });
        }
    }
    let passable = spots.iter().filter(|spot| spot.can_pass).count();
    tracing::debug!(passable, total = spots.len(), "spot map built");
    spots
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::BulletInit;
    use crate::types::{Direction, TankSide};

    fn bullet(x: f64, y: f64) -> Bullet {
        Bullet::new(
            1,
            BulletInit {
                side: TankSide::Player,
                tank_id: 1,
                direction: Direction::Right,
                speed: 0.12,
                power: 1,
                x,
                y,
            },
        )
    }

    #[test]
    fn test_row_and_col() {
        assert_eq!(N, 26);
        assert_eq!(get_row(27), 1);
        assert_eq!(get_col(27), 1);
        assert_eq!(get_row(675), 25);
        assert_eq!(get_col(675), 25);
    }

    #[test]
    fn test_spot_conversions_round_trip() {
        for row in 1..N {
            for col in 1..N {
                let t = row * N + col;
                let position = spot_to_tank_pos(t);
                assert_eq!(get_tank_spot(position), t);
            }
        }
        assert_eq!(spot_to_tank_pos(0), Point { x: -8.0, y: -8.0 });
        assert_eq!(spot_to_tank_pos(N + 1), Point { x: 0.0, y: 0.0 });
    }

    #[test]
    fn test_bullet_spot_is_asymmetric() {
        assert_eq!(get_bullet_spot(&bullet(11.0, 11.0)), 2 * N + 1);
        assert_eq!(get_bullet_spot(&bullet(9.0, 9.0)), N + 1);
    }

    #[test]
    fn test_edge_neighbours() {
        assert_eq!(left(0), None);
        assert_eq!(up(0), None);
        assert_eq!(right(N - 1), None);
        assert_eq!(down((N - 1) * N), None);
        assert_eq!(left(27), Some(26));
        assert_eq!(right(27), Some(28));
        assert_eq!(up(27), Some(1));
        assert_eq!(down(27), Some(53));
    }

    #[test]
    fn test_dirs_order() {
        let neighbours: Vec<Option<usize>> = DIRS.iter().map(|dir| dir(27)).collect();
        assert_eq!(neighbours, vec![Some(26), Some(28), Some(1), Some(53)]);
    }

    #[test]
    fn test_around_order_at_center() {
        let t = 5 * N + 5;
        assert_eq!(
            around(t),
            vec![
                4 * N + 5,
                4 * N + 4,
                5 * N + 4,
                6 * N + 4,
                6 * N + 5,
                6 * N + 6,
                5 * N + 6,
                4 * N + 6,
            ]
        );
    }

    #[test]
    fn test_around_is_bounded_at_corner() {
        assert_eq!(around(0), vec![N, N + 1, 1]);
        assert_eq!(around(N * N - 1).len(), 3);
    }

    #[test]
    fn test_build_spots_marks_borders_impassable() {
        let spots = build_spots(&TerrainMap::new());
        assert_eq!(spots.len(), N * N);
        for spot in spots.iter().take(N) {
            assert!(!spot.can_pass);
        }
        for row in 0..N {
            assert!(!spots[row * N].can_pass);
        }
        assert!(spots[N + 1].can_pass);
        assert!(spots[N * N - 1].can_pass);
    }

    #[test]
    fn test_build_spots_keeps_index_order() {
        let spots = build_spots(&TerrainMap::new());
        for (index, spot) in spots.iter().enumerate() {
            assert_eq!(spot.t, index);
        }
    }

    #[test]
    fn test_terrain_blocks_spots() {
        let mut brick = TerrainMap::new();
        brick.set_brick(0, 0, true);
        assert!(!build_spots(&brick)[N + 1].can_pass);

        let mut steel = TerrainMap::new();
        steel.set_steel(0, 0, true);
        assert!(!build_spots(&steel)[N + 1].can_pass);

        let mut river = TerrainMap::new();
        river.set_river(0, 0, true);
        assert!(!build_spots(&river)[N + 1].can_pass);
    }

    #[test]
    fn test_threshold_allows_touching_brick() {
        let mut terrain = TerrainMap::new();
        terrain.set_brick(0, 4, true);
        assert!(build_spots(&terrain)[N + 1].can_pass);
    }

    #[test]
    fn test_eagle_and_forest_do_not_block() {
        let mut terrain = TerrainMap::new();
        terrain.set_eagle(Some(Point { x: 0.0, y: 0.0 }));
        terrain.set_forest(0, 0, true);
        assert!(build_spots(&terrain)[N + 1].can_pass);
    }
}
