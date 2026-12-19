//! How fast a bot can reach a spot from which the eagle can be shot.

use crate::entities::Tank;
use crate::map::TerrainMap;
use crate::types::{Direction, Point};
use crate::values::move_speed;

use super::env::RelativePosition;
use super::lane::{scan_lane, LaneHitKind};
use super::spots::{get_tank_spot, spot_to_tank_pos, Spot, DIRS, N};

/// Maximum brick layers before the eagle.
pub const MAX_BRICKS: u32 = 3;
/// Maximum perpendicular offset that still overlaps the eagle.
pub const HIT_OFFSET: f64 = 9.0;

const DIRECTIONS: [Direction; 4] = [
    Direction::Up,
    Direction::Down,
    Direction::Left,
    Direction::Right,
];

/// Spots from which firing in some direction reaches the eagle.
///
/// A spot qualifies when the eagle is in front with a small perpendicular
/// offset and the lane scan reports the eagle with at most [`MAX_BRICKS`]
/// brick layers. Empty without an eagle or when it is already broken.
pub fn eagle_fire_spots(terrain: &TerrainMap, spots: &[Spot]) -> Vec<usize> {
    let Some(eagle) = terrain.eagle() else {
        return Vec::new();
    };
    if terrain.eagle_broken() {
        return Vec::new();
    }
    let mut result = Vec::new();
    for t in 0..N * N {
        if !spots.get(t).is_some_and(|spot| spot.can_pass) {
            continue;
        }
        let position = spot_to_tank_pos(t);
        let relative = RelativePosition::new(position, eagle);
        let aims = DIRECTIONS.iter().any(|&direction| {
            let info = relative.forward_info(direction);
            if info.length <= 0.0 || info.offset > HIT_OFFSET {
                return false;
            }
            let scan = scan_lane(terrain, &[], None, position, direction);
            scan.hit.kind == LaneHitKind::Eagle && scan.bricks <= MAX_BRICKS
        });
        if aims {
            result.push(t);
        }
    }
    result
}

/// Steps from every spot to the nearest eagle firing spot.
///
/// Multi-source BFS over passable spots in the fixed neighbour order;
/// unreachable spots stay -1.
pub fn eagle_reach_steps(terrain: &TerrainMap, spots: &[Spot]) -> Vec<i32> {
    let mut dist = vec![-1i32; N * N];
    let mut frontier = eagle_fire_spots(terrain, spots);
    for &t in &frontier {
        dist[t] = 0;
    }
    let mut step = 0;
    while !frontier.is_empty() {
        step += 1;
        let mut next = Vec::new();
        for u in frontier {
            for dir in DIRS {
                let Some(v) = dir(u) else {
                    continue;
                };
                if dist[v] != -1 || !spots.get(v).is_some_and(|spot| spot.can_pass) {
                    continue;
                }
                dist[v] = step;
                next.push(v);
            }
        }
        frontier = next;
    }
    dist
}

/// Milliseconds for a bot to reach the nearest firing spot.
pub fn eagle_reach_time(bot: &Tank, steps: &[i32]) -> f64 {
    let d = steps[get_tank_spot(Point { x: bot.x, y: bot.y })];
    if d < 0 {
        f64::INFINITY
    } else {
        (f64::from(d) * 8.0) / move_speed(bot.stats())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ai/eagle_threat.rs"]
mod tests;
