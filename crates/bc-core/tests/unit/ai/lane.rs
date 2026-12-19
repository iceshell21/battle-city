use super::*;

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-9
}

fn assert_rect(actual: Rect, expected: Rect) {
    assert!(
        close(actual.x, expected.x)
            && close(actual.y, expected.y)
            && close(actual.width, expected.width)
            && close(actual.height, expected.height),
        "expected {expected:?}, got {actual:?}"
    );
}

fn tank(x: f64, y: f64, side: TankSide, direction: Direction) -> Tank {
    let mut tank = Tank::new(1, side, x, y);
    tank.direction = direction;
    tank
}

#[test]
fn test_lane_rect_per_direction() {
    let pos = Point { x: 64.0, y: 64.0 };
    assert_rect(
        lane_rect(pos, Direction::Up, 0.0, 8.0, 0.0),
        Rect::new(70.0, 56.01, 3.0, 7.98),
    );
    assert_rect(
        lane_rect(pos, Direction::Down, 0.0, 8.0, 0.0),
        Rect::new(70.0, 80.01, 3.0, 7.98),
    );
    assert_rect(
        lane_rect(pos, Direction::Left, 0.0, 8.0, 0.0),
        Rect::new(56.01, 70.0, 7.98, 3.0),
    );
    assert_rect(
        lane_rect(pos, Direction::Right, 0.0, 8.0, 0.0),
        Rect::new(80.01, 70.0, 7.98, 3.0),
    );
}

#[test]
fn test_lane_rect_widens_with_margin() {
    let pos = Point { x: 64.0, y: 64.0 };
    assert_rect(
        lane_rect(pos, Direction::Up, 0.0, 8.0, FRIENDLY_MARGIN),
        Rect::new(68.0, 56.01, 7.0, 7.98),
    );
}

#[test]
fn test_edge_distance_per_direction() {
    let pos = Point { x: 64.0, y: 64.0 };
    assert_eq!(edge_distance(pos, Direction::Up), 64.0);
    assert_eq!(edge_distance(pos, Direction::Down), 128.0);
    assert_eq!(edge_distance(pos, Direction::Left), 64.0);
    assert_eq!(edge_distance(pos, Direction::Right), 128.0);
}

#[test]
fn test_eagle_guard_ring() {
    let mut terrain = TerrainMap::new();
    assert_eq!(eagle_guard(&terrain), None);
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    assert_eq!(
        eagle_guard(&terrain),
        Some(Rect::new(88.0, 184.0, 32.0, 32.0))
    );
}

#[test]
fn test_brick_in_front_plain_brick() {
    let mut terrain = TerrainMap::new();
    let pos = Point { x: 64.0, y: 64.0 };
    assert!(!brick_in_front(&terrain, pos, Direction::Up));
    terrain.set_brick(15, 17, true);
    assert!(brick_in_front(&terrain, pos, Direction::Up));
}

#[test]
fn test_brick_in_front_ignores_eagle_wall() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    terrain.set_brick(48, 25, true);
    let pos = Point { x: 96.0, y: 176.0 };
    assert!(!brick_in_front(&terrain, pos, Direction::Down));
}

#[test]
fn test_open_lane_returns_corridor() {
    let terrain = TerrainMap::new();
    let pos = Point { x: 64.0, y: 64.0 };
    assert_eq!(
        open_lane(&terrain, pos, Direction::Right, 20.0),
        Some(lane_rect(pos, Direction::Right, 0.0, 20.0, 0.0))
    );
}

#[test]
fn test_open_lane_stops_at_terrain() {
    let mut terrain = TerrainMap::new();
    terrain.set_brick(17, 22, true);
    let pos = Point { x: 64.0, y: 64.0 };
    assert_eq!(
        open_lane(&terrain, pos, Direction::Right, 100.0),
        Some(lane_rect(pos, Direction::Right, 0.0, 8.0, 0.0))
    );
}

#[test]
fn test_open_lane_is_capped_by_edge_and_max() {
    let terrain = TerrainMap::new();
    let near_edge = Point { x: 180.0, y: 64.0 };
    assert_eq!(
        open_lane(&terrain, near_edge, Direction::Right, 100.0),
        Some(lane_rect(near_edge, Direction::Right, 0.0, 12.0, 0.0))
    );
    let pos = Point { x: 64.0, y: 64.0 };
    assert_eq!(open_lane(&terrain, pos, Direction::Up, 0.0), None);
}

#[test]
fn test_should_dig() {
    let mut terrain = TerrainMap::new();
    let tank = tank(64.0, 64.0, TankSide::Bot, Direction::Up);
    assert!(!should_dig(&terrain, &tank));
    terrain.set_brick(15, 17, true);
    assert!(should_dig(&terrain, &tank));
}

#[test]
fn test_should_dig_rejects_eagle_wall() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    terrain.set_brick(48, 25, true);
    let tank = tank(96.0, 176.0, TankSide::Bot, Direction::Down);
    assert!(!should_dig(&terrain, &tank));
}

#[test]
fn test_scan_lane_edge_on_empty_field() {
    let terrain = TerrainMap::new();
    let scan = scan_lane(
        &terrain,
        &[],
        None,
        Point { x: 64.0, y: 64.0 },
        Direction::Up,
    );
    assert_eq!(
        scan,
        LaneScan {
            hit: LaneHit {
                kind: LaneHitKind::Edge,
                distance: 64.0
            },
            bricks: 0
        }
    );
}

#[test]
fn test_scan_lane_hits_bot() {
    let terrain = TerrainMap::new();
    let tanks = vec![tank(64.0, 40.0, TankSide::Bot, Direction::Up)];
    let scan = scan_lane(
        &terrain,
        &tanks,
        None,
        Point { x: 64.0, y: 64.0 },
        Direction::Up,
    );
    assert_eq!(scan.hit.kind, LaneHitKind::Bot);
    assert_eq!(scan.hit.distance, 8.0);
}

#[test]
fn test_scan_lane_widens_for_friendly_tank() {
    let terrain = TerrainMap::new();
    let tanks = vec![tank(74.0, 40.0, TankSide::Player, Direction::Up)];
    let scan = scan_lane(
        &terrain,
        &tanks,
        None,
        Point { x: 64.0, y: 64.0 },
        Direction::Up,
    );
    assert_eq!(scan.hit.kind, LaneHitKind::Player);
    assert_eq!(scan.hit.distance, 8.0);

    let narrow = lane_rect(Point { x: 64.0, y: 64.0 }, Direction::Up, 0.0, 64.0, 0.0);
    assert!(!test_collide(narrow, tanks[0].rect(), -EPSILON));
}

#[test]
fn test_scan_lane_hits_eagle() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    let scan = scan_lane(
        &terrain,
        &[],
        None,
        Point { x: 96.0, y: 170.0 },
        Direction::Down,
    );
    assert_eq!(scan.hit.kind, LaneHitKind::Eagle);
    assert_eq!(scan.hit.distance, 6.0);
}

#[test]
fn test_scan_lane_steel_stops_scan() {
    let mut terrain = TerrainMap::new();
    terrain.set_steel(7, 8, true);
    let scan = scan_lane(
        &terrain,
        &[],
        None,
        Point { x: 64.0, y: 64.0 },
        Direction::Up,
    );
    assert_eq!(scan.hit.kind, LaneHitKind::Steel);
    assert_eq!(scan.hit.distance, 0.0);
}

#[test]
fn test_scan_lane_counts_bricks() {
    let mut terrain = TerrainMap::new();
    terrain.set_brick(15, 17, true);
    let scan = scan_lane(
        &terrain,
        &[],
        None,
        Point { x: 64.0, y: 64.0 },
        Direction::Up,
    );
    assert_eq!(scan.hit.kind, LaneHitKind::Edge);
    assert_eq!(scan.bricks, 1);
}

#[test]
fn test_scan_lane_treats_guard_brick_as_eagle() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    terrain.set_brick(48, 25, true);
    let scan = scan_lane(
        &terrain,
        &[],
        None,
        Point { x: 96.0, y: 176.0 },
        Direction::Down,
    );
    assert_eq!(scan.hit.kind, LaneHitKind::Eagle);
    assert_eq!(scan.hit.distance, 0.0);
    assert_eq!(scan.bricks, 0);
}

#[test]
fn test_scan_lane_excludes_shooter() {
    let terrain = TerrainMap::new();
    let tanks = vec![tank(64.0, 40.0, TankSide::Bot, Direction::Up)];
    let scan = scan_lane(
        &terrain,
        &tanks,
        Some(&tanks[0]),
        Point { x: 64.0, y: 64.0 },
        Direction::Up,
    );
    assert_eq!(scan.hit.kind, LaneHitKind::Edge);
}

#[test]
fn test_scan_lane_keeps_earlier_candidate_on_tie() {
    let terrain = TerrainMap::new();
    let tanks = vec![
        tank(64.0, 40.0, TankSide::Bot, Direction::Up),
        tank(64.0, 40.0, TankSide::Player, Direction::Up),
    ];
    let scan = scan_lane(
        &terrain,
        &tanks,
        None,
        Point { x: 64.0, y: 64.0 },
        Direction::Up,
    );
    assert_eq!(scan.hit.kind, LaneHitKind::Bot);
}
