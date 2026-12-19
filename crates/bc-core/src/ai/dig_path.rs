//! Weighted shortest paths over the spot grid, digging through bricks.

use crate::constants::{BLOCK_SIZE, BRICK_SIZE, TANK_SIZE};
use crate::map::TerrainMap;
use crate::physics::geometry::test_collide;
use crate::physics::movement::CollisionSource;
use crate::physics::rect::Rect;

use super::lane::{eagle_guard, BULLET_OFFSET, BULLET_WIDTH};
use super::spots::{get_col, get_row, spot_to_tank_pos, DIRS, N};

/// Cost of one 4 px brick layer in spot steps.
pub const BRICK_LAYER_COST: f64 = 2.0;

/// Epsilon used by the standability probes.
const EPS: f64 = 0.01;

/// Distance and predecessor of every spot from one source.
#[derive(Debug, Clone, PartialEq)]
pub struct DigGraph {
    /// Cost from the source per spot; infinity when unreachable.
    pub dist: Vec<f64>,
    /// Previous spot on the shortest path, or -1.
    pub prev: Vec<i32>,
}

impl Default for DigGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl DigGraph {
    /// Creates a graph with every distance infinite and no predecessors.
    pub fn new() -> Self {
        Self {
            dist: vec![f64::INFINITY; N * N],
            prev: vec![-1; N * N],
        }
    }
}

/// 16x16 tank rectangle standing on a spot.
fn tank_rect(t: usize) -> Rect {
    let position = spot_to_tank_pos(t);
    Rect::new(position.x, position.y, TANK_SIZE, TANK_SIZE)
}

/// Rectangle shrunk by epsilon on every side.
fn shrink(rect: Rect) -> Rect {
    Rect::new(
        rect.x + EPS,
        rect.y + EPS,
        rect.width - 2.0 * EPS,
        rect.height - 2.0 * EPS,
    )
}

/// Whether a tank can stand on a spot without covering indestructible things.
///
/// Borders, steel, river and the eagle block; brick is deliberately ignored
/// because it can be shot away.
pub fn diggable(terrain: &TerrainMap, t: usize) -> bool {
    if get_row(t) == 0 || get_col(t) == 0 {
        return false;
    }
    let rect = shrink(tank_rect(t));
    if !terrain.steel_indices_in(rect).is_empty() || terrain.collide_river(rect, -EPS) {
        return false;
    }
    if let Some(eagle) = terrain.eagle_rect() {
        if test_collide(eagle, rect, -EPS) {
            return false;
        }
    }
    true
}

/// Whether a tank standing on a spot would cover brick.
pub fn has_bricks(terrain: &TerrainMap, t: usize) -> bool {
    !terrain.brick_indices_in(shrink(tank_rect(t))).is_empty()
}

/// Brick layers that must be destroyed between two adjacent spots.
///
/// Returns infinity when a layer belongs to the eagle wall or when its brick
/// lies only at the sides, outside the bullet band.
fn layers_to_dig(terrain: &TerrainMap, guard: Option<Rect>, u: usize, v: usize) -> f64 {
    let position = spot_to_tank_pos(u);
    let depth = BRICK_SIZE;
    let mut count = 0.0;
    for index in 0..2 {
        let offset = index as f64 * depth;
        let (layer, band) = if v + N == u || v == u + N {
            let y = if v + N == u {
                position.y - 8.0 + offset
            } else {
                position.y + 16.0 + offset
            };
            (
                Rect::new(position.x, y, BLOCK_SIZE, depth),
                Rect::new(position.x + BULLET_OFFSET, y, BULLET_WIDTH, depth),
            )
        } else {
            let x = if v + 1 == u {
                position.x - 8.0 + offset
            } else {
                position.x + 16.0 + offset
            };
            (
                Rect::new(x, position.y, depth, BLOCK_SIZE),
                Rect::new(x, position.y + BULLET_OFFSET, depth, BULLET_WIDTH),
            )
        };
        if terrain.brick_indices_in(shrink(layer)).is_empty() {
            continue;
        }
        if let Some(guard) = guard {
            if test_collide(guard, layer, -EPS) {
                return f64::INFINITY;
            }
        }
        if terrain.brick_indices_in(shrink(band)).is_empty() {
            return f64::INFINITY;
        }
        count += 1.0;
    }
    count
}

/// Tuning of a dig distance search.
#[derive(Clone, Copy, Default)]
pub struct DigOptions<'a> {
    /// Cost per brick layer; defaults to [`BRICK_LAYER_COST`], infinity means
    /// walking only.
    pub layer_cost: Option<f64>,
    /// Spots that must not be entered.
    pub avoid: Option<&'a dyn Fn(usize) -> bool>,
    /// Extra cost added when entering a spot.
    pub extra_cost: Option<&'a dyn Fn(usize) -> f64>,
}

impl DigOptions<'_> {
    /// Cost of one brick layer for this search.
    fn layer_cost(&self) -> f64 {
        self.layer_cost.unwrap_or(BRICK_LAYER_COST)
    }
}

/// Binary min-heap of `(value, priority)` pairs.
///
/// The comparison order matches the specification exactly: push stops at an
/// equal-priority parent, pop prefers the left child on equal priorities.
#[derive(Debug, Default)]
struct MinHeap {
    items: Vec<(usize, f64)>,
}

impl MinHeap {
    fn push(&mut self, value: usize, priority: f64) {
        self.items.push((value, priority));
        let mut index = self.items.len() - 1;
        while index > 0 {
            let parent = (index - 1) / 2;
            if self.items[parent].1 <= self.items[index].1 {
                break;
            }
            self.items.swap(parent, index);
            index = parent;
        }
    }

    fn pop(&mut self) -> Option<(usize, f64)> {
        let top = *self.items.first()?;
        let last = self.items.pop()?;
        if !self.items.is_empty() {
            self.items[0] = last;
            let mut index = 0;
            loop {
                let left = 2 * index + 1;
                let right = left + 1;
                let mut smallest = index;
                if left < self.items.len() && self.items[left].1 < self.items[smallest].1 {
                    smallest = left;
                }
                if right < self.items.len() && self.items[right].1 < self.items[smallest].1 {
                    smallest = right;
                }
                if smallest == index {
                    break;
                }
                self.items.swap(smallest, index);
                index = smallest;
            }
        }
        Some(top)
    }
}

/// Single-source Dijkstra over the spots, allowing brick digging.
///
/// Walking one spot costs 1, each brick layer adds the layer cost, and
/// `extra_cost` is added when entering a spot. Neighbour order is the fixed
/// `dirs` order and relaxation is strict, so equal-cost alternatives keep the
/// first predecessor.
pub fn dig_distances(terrain: &TerrainMap, start: usize, options: &DigOptions<'_>) -> DigGraph {
    let mut graph = DigGraph::new();
    let mut passable = vec![-1i8; N * N];
    let guard = eagle_guard(terrain);
    let mut heap = MinHeap::default();
    graph.dist[start] = 0.0;
    heap.push(start, 0.0);

    while let Some((u, d)) = heap.pop() {
        if d > graph.dist[u] {
            continue;
        }
        for dir in DIRS {
            let Some(v) = dir(u) else {
                continue;
            };
            if passable[v] == -1 {
                let allowed = diggable(terrain, v) && !options.avoid.is_some_and(|avoid| avoid(v));
                passable[v] = if allowed { 1 } else { 0 };
            }
            if passable[v] != 1 {
                continue;
            }
            let layers = layers_to_dig(terrain, guard, u, v);
            let mut cost = d + 1.0;
            if layers != 0.0 {
                cost += options.layer_cost() * layers;
            }
            if let Some(extra) = options.extra_cost {
                cost += extra(v);
            }
            if cost < graph.dist[v] {
                graph.dist[v] = cost;
                graph.prev[v] = u as i32;
                heap.push(v, cost);
            }
        }
    }

    let reached = graph
        .dist
        .iter()
        .filter(|distance| distance.is_finite())
        .count();
    tracing::debug!(start, reached, "dig distances computed");
    graph
}

/// Spot sequence from the source to `end`, or `None` when unreachable.
pub fn dig_path(graph: &DigGraph, end: usize) -> Option<Vec<usize>> {
    if graph.dist[end] == f64::INFINITY {
        return None;
    }
    let mut path = vec![end];
    let mut current = end;
    while graph.prev[current] != -1 {
        current = graph.prev[current] as usize;
        path.push(current);
    }
    path.reverse();
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Point;

    #[test]
    fn test_dig_graph_defaults() {
        let graph = DigGraph::new();
        assert!(graph.dist.iter().all(|distance| distance.is_infinite()));
        assert!(graph.prev.iter().all(|previous| *previous == -1));
        assert_eq!(graph.dist.len(), N * N);
    }

    #[test]
    fn test_diggable_rejects_borders() {
        let terrain = TerrainMap::new();
        assert!(!diggable(&terrain, 0));
        assert!(!diggable(&terrain, N));
        assert!(diggable(&terrain, N + 1));
    }

    #[test]
    fn test_diggable_rejects_steel_river_eagle() {
        let spot = N + 1;

        let mut steel = TerrainMap::new();
        steel.set_steel(0, 0, true);
        assert!(!diggable(&steel, spot));

        let mut river = TerrainMap::new();
        river.set_river(0, 0, true);
        assert!(!diggable(&river, spot));

        let mut eagle = TerrainMap::new();
        eagle.set_eagle(Some(Point { x: 0.0, y: 0.0 }));
        assert!(!diggable(&eagle, spot));
    }

    #[test]
    fn test_diggable_ignores_brick() {
        let mut terrain = TerrainMap::new();
        terrain.set_brick(0, 0, true);
        assert!(diggable(&terrain, N + 1));
    }

    #[test]
    fn test_has_bricks() {
        let mut terrain = TerrainMap::new();
        assert!(!has_bricks(&terrain, N + 1));
        terrain.set_brick(0, 0, true);
        assert!(has_bricks(&terrain, N + 1));
    }

    fn brick_column(terrain: &mut TerrainMap, col: usize) {
        for row in 0..4 {
            terrain.set_brick(row, col, true);
        }
    }

    #[test]
    fn test_layers_to_dig_open_move_is_zero() {
        let terrain = TerrainMap::new();
        assert_eq!(layers_to_dig(&terrain, None, N + 1, N + 2), 0.0);
    }

    #[test]
    fn test_layers_to_dig_counts_layers() {
        let mut terrain = TerrainMap::new();
        brick_column(&mut terrain, 4);
        brick_column(&mut terrain, 5);
        assert_eq!(layers_to_dig(&terrain, None, N + 1, N + 2), 2.0);
    }

    #[test]
    fn test_layers_to_dig_side_only_brick_is_infinite() {
        let mut terrain = TerrainMap::new();
        terrain.set_brick(0, 4, true);
        assert!(layers_to_dig(&terrain, None, N + 1, N + 2).is_infinite());
    }

    fn brick_row(terrain: &mut TerrainMap, row: usize, col: usize) {
        for offset in 0..4 {
            terrain.set_brick(row, col + offset, true);
        }
    }

    #[test]
    fn test_layers_to_dig_eagle_wall_is_infinite() {
        let mut terrain = TerrainMap::new();
        terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
        brick_row(&mut terrain, 46, 22);
        let guard = eagle_guard(&terrain);
        let up = 25 * N + 12;
        assert!(layers_to_dig(&terrain, guard, up, up - N).is_infinite());
    }

    #[test]
    fn test_dig_distances_open_ground() {
        let terrain = TerrainMap::new();
        let graph = dig_distances(&terrain, N + 1, &DigOptions::default());
        assert_eq!(graph.dist[N + 2], 1.0);
        assert_eq!(graph.dist[2 * N + 1], 1.0);
        assert_eq!(graph.prev[N + 2], (N + 1) as i32);
    }

    #[test]
    fn test_dig_distances_adds_brick_cost() {
        let mut terrain = TerrainMap::new();
        brick_column(&mut terrain, 4);
        brick_column(&mut terrain, 5);
        let graph = dig_distances(&terrain, N + 1, &DigOptions::default());
        assert_eq!(graph.dist[N + 2], 1.0 + 2.0 * 2.0);
    }

    #[test]
    fn test_dig_distances_infinite_layer_cost_never_digs() {
        let mut terrain = TerrainMap::new();
        brick_column(&mut terrain, 4);
        brick_column(&mut terrain, 5);
        let options = DigOptions {
            layer_cost: Some(f64::INFINITY),
            ..DigOptions::default()
        };
        let graph = dig_distances(&terrain, N + 1, &options);
        assert!(graph.dist[N + 2].is_infinite());
    }

    #[test]
    fn test_dig_distances_avoid_and_extra_cost() {
        let terrain = TerrainMap::new();
        let avoid = |t: usize| t == N + 2;
        let options = DigOptions {
            avoid: Some(&avoid),
            ..DigOptions::default()
        };
        let graph = dig_distances(&terrain, N + 1, &options);
        assert!(graph.dist[N + 2].is_infinite());

        let extra = |_t: usize| 10.0;
        let options = DigOptions {
            extra_cost: Some(&extra),
            ..DigOptions::default()
        };
        let graph = dig_distances(&terrain, N + 1, &options);
        assert_eq!(graph.dist[N + 2], 11.0);
    }

    #[test]
    fn test_min_heap_pops_ascending_with_left_child_preference() {
        let mut heap = MinHeap::default();
        heap.push(1, 5.0);
        heap.push(2, 3.0);
        heap.push(3, 3.0);
        heap.push(4, 1.0);
        assert_eq!(heap.pop(), Some((4, 1.0)));
        assert_eq!(heap.pop(), Some((2, 3.0)));
        assert_eq!(heap.pop(), Some((3, 3.0)));
        assert_eq!(heap.pop(), Some((1, 5.0)));
        assert_eq!(heap.pop(), None);
    }

    #[test]
    fn test_dig_path_reconstruction() {
        let terrain = TerrainMap::new();
        let graph = dig_distances(&terrain, N + 1, &DigOptions::default());
        assert_eq!(dig_path(&graph, N + 2), Some(vec![N + 1, N + 2]));
        assert_eq!(dig_path(&graph, N + 1), Some(vec![N + 1]));
        let empty = DigGraph::new();
        assert_eq!(dig_path(&empty, N + 2), None);
    }

    #[test]
    fn test_dig_path_keeps_first_predecessor_on_tie() {
        let terrain = TerrainMap::new();
        let graph = dig_distances(&terrain, N + 1, &DigOptions::default());
        assert_eq!(
            dig_path(&graph, 2 * N + 2),
            Some(vec![N + 1, N + 2, 2 * N + 2])
        );
    }
}
