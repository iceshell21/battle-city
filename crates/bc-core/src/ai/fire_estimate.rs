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
mod tests {
    use super::*;
    use crate::ai::spots::N;

    fn spot(row: usize, col: usize) -> usize {
        row * N + col
    }

    fn estimate(brick_count: u32, steel_count: u32) -> FireEstimate {
        FireEstimate {
            source: 0,
            target: 0,
            distance: 0.0,
            brick_count,
            steel_count,
        }
    }

    #[test]
    fn test_ai_fire_count_and_resist() {
        assert_eq!(get_ai_fire_count(&estimate(0, 0)), 1);
        assert_eq!(get_ai_fire_count(&estimate(3, 0)), 1);
        assert_eq!(get_ai_fire_count(&estimate(4, 0)), 2);
        assert_eq!(get_fire_resist(&estimate(2, 1)), 102);
        assert_eq!(get_fire_resist(&estimate(0, 2)), 200);
    }

    #[test]
    fn test_origin_entry() {
        let map = get_ideal_fire_est_map(&TerrainMap::new(), spot(5, 5));
        let origin = map.get(spot(5, 5)).expect("origin entry");
        assert_eq!(origin.distance, 0.0);
        assert_eq!((origin.brick_count, origin.steel_count), (0, 0));
    }

    #[test]
    fn test_distance_progression() {
        let map = get_ideal_fire_est_map(&TerrainMap::new(), spot(1, 1));
        assert_eq!(map.get(spot(1, 2)).map(|e| e.distance), Some(8.0));
        assert_eq!(map.get(spot(1, 3)).map(|e| e.distance), Some(16.0));
        assert_eq!(map.get(spot(2, 1)).map(|e| e.distance), Some(8.0));
    }

    #[test]
    fn test_brick_counting_per_probe() {
        let mut terrain = TerrainMap::new();
        terrain.set_brick(1, 2, true);
        terrain.set_brick(1, 3, true);
        let map = get_ideal_fire_est_map(&terrain, spot(1, 1));
        let target = map.get(spot(1, 2)).expect("target entry");
        assert_eq!(target.brick_count, 2);
        assert_eq!(target.steel_count, 0);
    }

    #[test]
    fn test_steel_counted_once_per_step() {
        let mut terrain = TerrainMap::new();
        terrain.set_steel(0, 0, true);
        terrain.set_steel(0, 1, true);
        let map = get_ideal_fire_est_map(&terrain, spot(1, 1));
        let target = map.get(spot(1, 2)).expect("target entry");
        assert_eq!(target.steel_count, 1);
        assert_eq!(target.brick_count, 0);
    }

    #[test]
    fn test_merge_keeps_higher_resistance_and_order() {
        let mut a = EstMap::default();
        a.set(5, estimate(1, 0));
        a.set(6, estimate(3, 0));

        let mut b = EstMap::default();
        b.set(5, estimate(2, 0));
        b.set(7, estimate(0, 0));
        b.set(6, estimate(1, 0));

        merge_est_map(&mut a, &b);
        let keys: Vec<usize> = a.iter().map(|(key, _)| key).collect();
        assert_eq!(keys, vec![5, 6, 7]);
        assert_eq!(a.get(5).map(|e| e.brick_count), Some(2));
        assert_eq!(a.get(6).map(|e| e.brick_count), Some(3));
    }

    #[test]
    fn test_calculate_combines_weak_spots() {
        let terrain = TerrainMap::new();
        assert!(calculate_fire_estimate_map(&[], &terrain).is_empty());
        let map = calculate_fire_estimate_map(&[spot(1, 1), spot(5, 5)], &terrain);
        assert!(map.get(spot(1, 1)).is_some());
        assert!(map.get(spot(5, 5)).is_some());
    }
}
