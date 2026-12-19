//! Fire estimates: brick and steel counts along a shot from a spot.

use crate::map::TerrainMap;
use crate::physics::rect::Rect;
use crate::types::{Direction, Point};

use super::spots::{down, get_col, get_row, left, right, up};

/// How many brick/steel layers a shot from a spot to a target crosses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FireEstimate {
    /// Spot the estimate belongs to (the map key).
    pub source: usize,
    /// Spot the shot was fired from.
    pub target: usize,
    /// Distance in pixels between the two spots.
    pub distance: f64,
    /// Brick layers crossed.
    pub brick_count: u32,
    /// Steel layers crossed.
    pub steel_count: u32,
}

/// Shots the AI uses against the eagle: at most two, so the eagle is not
/// too easy to destroy.
pub fn get_ai_fire_count(estimate: &FireEstimate) -> u32 {
    if estimate.brick_count <= 3 {
        1
    } else {
        2
    }
}

/// Fire resistance: steel weighs far more than brick.
pub fn get_fire_resist(estimate: &FireEstimate) -> u32 {
    estimate.brick_count + estimate.steel_count * 100
}

const E: f64 = 0.1;

fn any_steel(terrain: &TerrainMap, rect: Rect) -> bool {
    !terrain.steel_indices_in(rect).is_empty()
}

fn any_brick(terrain: &TerrainMap, rect: Rect) -> bool {
    !terrain.brick_indices_in(rect).is_empty()
}

fn neighbour(t: usize, direction: Direction) -> Option<usize> {
    match direction {
        Direction::Left => left(t),
        Direction::Right => right(t),
        Direction::Up => up(t),
        Direction::Down => down(t),
    }
}

/// Insertion-ordered map of estimates keyed by spot.
///
/// Replacing a value keeps the key at its original position, matching the
/// iteration order of the specification's map.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EstMap {
    entries: Vec<(usize, FireEstimate)>,
}

impl EstMap {
    /// Looks up one spot.
    pub fn get(&self, key: usize) -> Option<&FireEstimate> {
        self.entries
            .iter()
            .find(|(entry_key, _)| *entry_key == key)
            .map(|(_, value)| value)
    }

    /// Inserts or replaces an estimate without moving an existing key.
    pub fn set(&mut self, key: usize, value: FireEstimate) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|(entry_key, _)| *entry_key == key)
        {
            entry.1 = value;
        } else {
            self.entries.push((key, value));
        }
    }

    /// Iterates in first-insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &FireEstimate)> {
        self.entries.iter().map(|(key, value)| (*key, value))
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the map is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Cumulative estimate map of one spot: for every spot on the four rays,
/// the brick/steel layers a shot from the origin crosses to reach it.
///
/// Rays do not stop at obstacles and counts accumulate; the origin entry has
/// distance zero.
pub fn get_ideal_fire_est_map(terrain: &TerrainMap, t: usize) -> EstMap {
    let mut map = EstMap::default();
    map.set(
        t,
        FireEstimate {
            source: t,
            target: t,
            distance: 0.0,
            brick_count: 0,
            steel_count: 0,
        },
    );

    for direction in [
        Direction::Left,
        Direction::Right,
        Direction::Up,
        Direction::Down,
    ] {
        let mut last = t;
        let mut next = neighbour(last, direction);
        let mut brick_count = 0;
        let mut steel_count = 0;
        let mut distance = 8.0;
        while let Some(current) = next {
            let start = Point {
                x: get_col(last) as f64 * 8.0,
                y: get_row(last) as f64 * 8.0,
            };
            let end = Point {
                x: get_col(current) as f64 * 8.0,
                y: get_row(current) as f64 * 8.0,
            };
            let (r1, r2) = match direction {
                Direction::Left => (
                    Rect::new(end.x + 4.0 + E, end.y - E, 4.0 - 2.0 * E, 2.0 * E),
                    Rect::new(end.x + E, end.y - E, 4.0 - 2.0 * E, 2.0 * E),
                ),
                Direction::Right => (
                    Rect::new(start.x + E, start.y - E, 4.0 - 2.0 * E, 2.0 * E),
                    Rect::new(start.x + E + 4.0, start.y - E, 4.0 - 2.0 * E, 2.0 * E),
                ),
                Direction::Up => (
                    Rect::new(end.x - E, end.y + E + 4.0, 2.0 * E, 4.0 - 2.0 * E),
                    Rect::new(end.x - E, end.y + E, 2.0 * E, 4.0 - 2.0 * E),
                ),
                Direction::Down => (
                    Rect::new(start.x - E, start.y + E, 2.0 * E, 4.0 - 2.0 * E),
                    Rect::new(start.x - E, start.y + E + 4.0, 2.0 * E, 4.0 - 2.0 * E),
                ),
            };

            if any_steel(terrain, r1) || any_steel(terrain, r2) {
                steel_count += 1;
            } else {
                if any_brick(terrain, r1) {
                    brick_count += 1;
                }
                if any_brick(terrain, r2) {
                    brick_count += 1;
                }
            }

            map.set(
                current,
                FireEstimate {
                    source: current,
                    target: t,
                    distance,
                    brick_count,
                    steel_count,
                },
            );
            last = current;
            next = neighbour(current, direction);
            distance += 8.0;
        }
    }
    map
}

/// Merges `b` into `a`: an entry replaces the current one only when its fire
/// resistance is strictly higher, so equal entries keep the earlier value.
pub fn merge_est_map(a: &mut EstMap, b: &EstMap) {
    for (key, value) in b.iter() {
        let replace = match a.get(key) {
            None => true,
            Some(current) => get_fire_resist(current) < get_fire_resist(value),
        };
        if replace {
            a.set(key, *value);
        }
    }
}

/// Union of the estimate maps of several weak spots.
pub fn calculate_fire_estimate_map(weak_spots: &[usize], terrain: &TerrainMap) -> EstMap {
    let mut map = EstMap::default();
    for &spot in weak_spots {
        let estimate = get_ideal_fire_est_map(terrain, spot);
        merge_est_map(&mut map, &estimate);
    }
    tracing::debug!(entries = map.len(), "fire estimate map calculated");
    map
}

#[cfg(test)]
#[path = "../../tests/unit/ai/fire_estimate.rs"]
mod tests;
