use super::*;
use crate::map::TerrainMap;

#[derive(Default)]
struct FakeWorld {
    bricks: Vec<Rect>,
    eagle: Option<Rect>,
    tanks: Vec<TankOccupancy>,
}

impl CollisionSource for FakeWorld {
    fn eagle_rect(&self) -> Option<Rect> {
        self.eagle
    }
    fn collides_brick(&self, rect: Rect, threshold: f64) -> bool {
        self.bricks
            .iter()
            .any(|brick| test_collide(*brick, rect, threshold))
    }
    fn collides_steel(&self, _rect: Rect, _threshold: f64) -> bool {
        false
    }
    fn collides_river(&self, _rect: Rect, _threshold: f64) -> bool {
        false
    }
    fn tanks(&self) -> Vec<TankOccupancy> {
        self.tanks.clone()
    }
}

fn tank(id: u64, x: f64, y: f64, direction: Direction) -> TankOccupancy {
    TankOccupancy {
        id,
        direction,
        rect: Rect::new(x, y, 16.0, 16.0),
        reserved: Rect::new(x, y, 16.0, 16.0),
        alive: true,
    }
}

#[test]
fn test_allows_open_ground() {
    let world = FakeWorld::default();
    assert!(can_tank_move(
        &world,
        &tank(1, 64.0, 64.0, Direction::Up),
        MOVE_THRESHOLD
    ));
}

#[test]
fn test_blocks_out_of_field() {
    let world = FakeWorld::default();
    assert!(!can_tank_move(
        &world,
        &tank(1, 200.0, 64.0, Direction::Up),
        MOVE_THRESHOLD
    ));
}

#[test]
fn test_blocks_tank_at_map_bounds_and_bricks() {
    let empty = TerrainMap::new();
    let open = tank(1, 32.0, 32.0, Direction::Up);
    assert!(can_tank_move(&empty, &open, MOVE_THRESHOLD));
    assert!(!can_tank_move(
        &empty,
        &tank(1, -1.0, 32.0, Direction::Up),
        MOVE_THRESHOLD
    ));
    assert!(!can_tank_move(
        &empty,
        &tank(1, 193.0, 32.0, Direction::Up),
        MOVE_THRESHOLD
    ));

    let mut brick = TerrainMap::new();
    for row in 8..12 {
        for col in 8..12 {
            brick.set_brick(row, col, true);
        }
    }
    assert!(!can_tank_move(&brick, &open, MOVE_THRESHOLD));

    let mut snow = TerrainMap::new();
    snow.set_snow(2, 2, true);
    assert!(can_tank_move(&snow, &open, MOVE_THRESHOLD));
}

#[test]
fn test_blocks_brick_and_eagle() {
    let world = FakeWorld {
        bricks: vec![Rect::new(70.0, 64.0, 4.0, 4.0)],
        ..FakeWorld::default()
    };
    assert!(!can_tank_move(
        &world,
        &tank(1, 64.0, 64.0, Direction::Up),
        MOVE_THRESHOLD
    ));
    let world = FakeWorld {
        eagle: Some(Rect::new(64.0, 60.0, 16.0, 16.0)),
        ..FakeWorld::default()
    };
    assert!(!can_tank_move(
        &world,
        &tank(1, 64.0, 64.0, Direction::Up),
        MOVE_THRESHOLD
    ));
}

#[test]
fn test_blocks_only_tanks_in_front() {
    let world = FakeWorld {
        tanks: vec![tank(2, 64.0, 50.0, Direction::Up)],
        ..FakeWorld::default()
    };
    let mover = tank(1, 64.0, 64.0, Direction::Up);
    assert!(!can_tank_move(&world, &mover, MOVE_THRESHOLD));

    let world = FakeWorld {
        tanks: vec![tank(2, 64.0, 80.0, Direction::Up)],
        ..FakeWorld::default()
    };
    assert!(can_tank_move(&world, &mover, MOVE_THRESHOLD));
}

#[test]
fn test_stacked_tanks_do_not_block() {
    let world = FakeWorld {
        tanks: vec![tank(2, 64.0, 64.0, Direction::Up)],
        ..FakeWorld::default()
    };
    assert!(can_tank_move(
        &world,
        &tank(1, 64.0, 64.0, Direction::Up),
        MOVE_THRESHOLD
    ));
}
