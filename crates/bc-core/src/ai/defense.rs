//! Defensive positioning around the eagle: intercept spots and dig routes.

use crate::constants::{BLOCK_SIZE, FIELD_SIZE};
use crate::map::TerrainMap;
use crate::types::Point;

use super::dig_path::{dig_distances, dig_path, diggable, has_bricks, DigOptions};
use super::spots::N;

/// Steps a defense route must save to count as worth digging.
pub const MIN_SAVING: f64 = 12.0;
/// Maximum cost of a defense route in steps.
pub const MAX_ROUTE_COST: f64 = 24.0;

/// Converts a top-left position to a spot index, or `None` outside the field.
///
/// No rounding is applied: callers only pass multiples of 8, exactly like the
/// specification.
pub fn to_spot(pos: Point) -> Option<usize> {
    if pos.x < 0.0
        || pos.y < 0.0
        || pos.x > FIELD_SIZE - BLOCK_SIZE
        || pos.y > FIELD_SIZE - BLOCK_SIZE
    {
        return None;
    }
    Some(((pos.y + 8.0) / 8.0) as usize * N + ((pos.x + 8.0) / 8.0) as usize)
}

/// Intercept positions on the four sides of the eagle.
///
/// Each side is 1.5 blocks away, just outside the wall, and may shift by 8 px
/// within the range that still blocks a bullet. The first position without
/// brick wins, otherwise the first valid one; a side with no valid position is
/// skipped. Sides are returned in up, down, left, right order.
pub fn intercept_spots(terrain: &TerrainMap) -> Vec<usize> {
    let Some(eagle) = terrain.eagle() else {
        return Vec::new();
    };
    let gap = 1.5 * BLOCK_SIZE;
    let shifts = [0.0, -8.0, 8.0];
    let sides = [
        shifts.map(|offset| Point {
            x: eagle.x + offset,
            y: eagle.y - gap,
        }),
        shifts.map(|offset| Point {
            x: eagle.x + offset,
            y: eagle.y + gap,
        }),
        shifts.map(|offset| Point {
            x: eagle.x - gap,
            y: eagle.y + offset,
        }),
        shifts.map(|offset| Point {
            x: eagle.x + gap,
            y: eagle.y + offset,
        }),
    ];
    let mut spots = Vec::new();
    for positions in sides {
        let valid: Vec<usize> = positions
            .iter()
            .filter_map(|&pos| to_spot(pos))
            .filter(|&t| diggable(terrain, t))
            .collect();
        let spot = valid
            .iter()
            .copied()
            .find(|&t| !has_bricks(terrain, t))
            .or_else(|| valid.first().copied());
        if let Some(spot) = spot {
            spots.push(spot);
        }
    }
    tracing::trace!(spots = spots.len(), "intercept spots collected");
    spots
}

/// Dig routes between intercept spots that would shorten the defense.
///
/// For every ordered pair of intercept spots, a route is kept when digging
/// costs at most [`MAX_ROUTE_COST`] and saves at least [`MIN_SAVING`] steps
/// over walking. When the start spot has bricks, the walking distance is
/// infinite, so every reachable pair produces a route.
pub fn defense_routes(terrain: &TerrainMap) -> Vec<Vec<usize>> {
    let spots = intercept_spots(terrain);
    let mut routes = Vec::new();
    for (index, &start) in spots.iter().enumerate() {
        let dig = dig_distances(terrain, start, &DigOptions::default());
        let walk = if has_bricks(terrain, start) {
            None
        } else {
            Some(dig_distances(
                terrain,
                start,
                &DigOptions {
                    layer_cost: Some(f64::INFINITY),
                    ..DigOptions::default()
                },
            ))
        };
        for &end in &spots[index + 1..] {
            let walk_distance = match &walk {
                Some(graph) if !has_bricks(terrain, end) => graph.dist[end],
                _ => f64::INFINITY,
            };
            if dig.dist[end] <= MAX_ROUTE_COST && walk_distance - dig.dist[end] >= MIN_SAVING {
                if let Some(path) = dig_path(&dig, end) {
                    routes.push(path);
                }
            }
        }
    }
    tracing::debug!(routes = routes.len(), "defense routes computed");
    routes
}

#[cfg(test)]
#[path = "../../tests/unit/ai/defense.rs"]
mod tests;
