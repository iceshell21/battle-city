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
fn test_tiers_ai_fire_count_by_brick_count() {
    assert_eq!(get_ai_fire_count(&estimate(2, 0)), 1);
    assert_eq!(get_ai_fire_count(&estimate(4, 0)), 2);
    assert_eq!(get_ai_fire_count(&estimate(6, 0)), 2);
}

#[test]
fn test_weights_steel_at_100_in_fire_resist() {
    assert_eq!(get_fire_resist(&estimate(1, 1)), 101);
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
