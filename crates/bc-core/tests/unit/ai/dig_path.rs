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
