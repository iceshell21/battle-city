use super::*;

#[test]
fn test_to_spot_converts_inside_field() {
    assert_eq!(to_spot(Point { x: 0.0, y: 0.0 }), Some(N + 1));
    assert_eq!(to_spot(Point { x: 192.0, y: 192.0 }), Some(N * N - 1));
}

#[test]
fn test_to_spot_rejects_outside_field() {
    assert_eq!(to_spot(Point { x: -1.0, y: 0.0 }), None);
    assert_eq!(to_spot(Point { x: 200.0, y: 0.0 }), None);
    assert_eq!(to_spot(Point { x: 0.0, y: 200.0 }), None);
}

#[test]
fn test_intercept_spots_without_eagle() {
    assert!(intercept_spots(&TerrainMap::new()).is_empty());
}

#[test]
fn test_intercept_spots_order_and_bounds() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    assert_eq!(
        intercept_spots(&terrain),
        vec![22 * N + 13, 25 * N + 10, 25 * N + 16]
    );
}

#[test]
fn test_intercept_spots_prefers_without_bricks() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    terrain.set_brick(42, 24, true);
    let spots = intercept_spots(&terrain);
    assert_eq!(spots[0], 22 * N + 14);
}

#[test]
fn test_defense_routes_open_terrain_is_empty() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    assert!(defense_routes(&terrain).is_empty());
}

#[test]
fn test_defense_routes_is_deterministic() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    terrain.set_brick(20, 10, true);
    assert_eq!(defense_routes(&terrain), defense_routes(&terrain));
}
