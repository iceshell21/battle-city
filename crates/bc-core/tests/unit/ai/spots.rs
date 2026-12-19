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
