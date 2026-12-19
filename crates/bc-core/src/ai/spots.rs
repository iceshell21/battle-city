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
#[path = "../../tests/unit/ai/spots.rs"]
mod tests;
