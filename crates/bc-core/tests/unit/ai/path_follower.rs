use super::*;
use crate::ai::pathfinding::find_path;
use crate::ai::spots::{build_spots, get_tank_spot, spot_to_tank_pos, N};
use crate::map::TerrainMap;
use crate::systems::movement::apply_input;
use crate::types::{Point, TankSide};

fn tank(x: f64, y: f64) -> Tank {
    Tank::new(1, TankSide::Bot, x, y)
}

fn spot(row: usize, col: usize) -> usize {
    row * N + col
}

#[test]
fn test_default_is_done() {
    let follower = PathFollower::default();
    assert!(follower.done);
    assert_eq!(follower.heading(), None);
}

#[test]
fn test_begin_rejects_short_paths() {
    let mut follower = PathFollower::default();
    let tank = tank(0.0, 0.0);
    assert!(!follower.begin(&tank, None));
    assert!(!follower.begin(&tank, Some(&[spot(1, 1)])));
}

#[test]
fn test_begin_starts_at_tank_spot_or_zero() {
    let mut follower = PathFollower::default();
    let tank = tank(8.0, 0.0);
    let path = [spot(1, 1), spot(1, 2), spot(2, 2)];
    assert!(follower.begin(&tank, Some(&path)));
    assert_eq!(follower.path_index, 2);

    let mut missing = PathFollower::default();
    let far = [spot(5, 5), spot(5, 6)];
    assert!(missing.begin(&tank, Some(&far)));
    assert_eq!(missing.path_index, 1);
}

#[test]
fn test_straight_run_is_merged() {
    let mut follower = PathFollower::default();
    let tank = tank(0.0, 0.0);
    let path = [spot(1, 1), spot(1, 2), spot(1, 3)];
    assert!(follower.begin(&tank, Some(&path)));
    assert_eq!(follower.path_index, 2);
    assert_eq!(follower.segment_direction, Direction::Right);
    assert_eq!(follower.segment_axis, Axis::X);
    assert_eq!(follower.segment_sign, 1);
    assert_eq!(follower.segment_target, 16.0);
    assert!(follower.turning);
}

#[test]
fn test_end_of_path_sets_done() {
    let mut follower = PathFollower::default();
    let tank = tank(16.0, 0.0);
    let path = [spot(1, 1), spot(1, 2)];
    assert!(follower.begin(&tank, Some(&path)));
    assert!(!follower.done);
    follower.next_segment(&tank);
    assert!(follower.done);
}

#[test]
fn test_advancing_requires_facing_and_distance() {
    let mut follower = PathFollower::default();
    let mut tank = tank(0.0, 0.0);
    let path = [spot(1, 1), spot(1, 3)];
    assert!(follower.begin(&tank, Some(&path)));
    assert_eq!(follower.advancing(&tank), None);
    follower.turning = false;
    tank.direction = Direction::Right;
    assert_eq!(follower.advancing(&tank), Some(Direction::Right));
    tank.x = 16.0;
    assert_eq!(follower.advancing(&tank), None);
}

#[test]
fn test_heading_until_done() {
    let mut follower = PathFollower::default();
    let tank = tank(0.0, 0.0);
    assert!(follower.begin(&tank, Some(&[spot(1, 1), spot(1, 2)])));
    assert_eq!(follower.heading(), Some(Direction::Right));
    follower.done = true;
    assert_eq!(follower.heading(), None);
}

#[test]
fn test_step_turns_first_then_moves() {
    let mut follower = PathFollower::default();
    let mut tank = tank(0.0, 0.0);
    assert!(follower.begin(&tank, Some(&[spot(1, 1), spot(1, 3)])));

    let turn = follower.step(&tank, 16.0);
    assert_eq!(
        turn.movement,
        Some(Input::Turn {
            direction: Direction::Right
        })
    );
    assert_eq!(turn.status, FollowStatus::Moving);

    tank.direction = Direction::Right;
    let forward = follower.step(&tank, 16.0);
    assert_eq!(
        forward.movement,
        Some(Input::Forward {
            max_distance: Some(16.0)
        })
    );
    assert_eq!(forward.status, FollowStatus::Moving);
}

#[test]
fn test_step_arrives_and_tolerates_overshoot() {
    let mut follower = PathFollower::default();
    let mut tank = tank(0.0, 0.0);
    assert!(follower.begin(&tank, Some(&[spot(1, 1), spot(1, 2)])));
    tank.direction = Direction::Right;
    follower.turning = false;

    tank.x = 17.0;
    let step = follower.step(&tank, 16.0);
    assert_eq!(step.movement, None);
    assert_eq!(step.status, FollowStatus::Arrived);
}

#[test]
fn test_step_reports_blocked_after_timeout() {
    let mut follower = PathFollower::default();
    let tank = tank(0.0, 0.0);
    assert!(follower.begin(&tank, Some(&[spot(1, 1), spot(1, 3)])));

    let mut blocked = false;
    for _ in 0..13 {
        let step = follower.step(&tank, 16.0);
        if step.status == FollowStatus::Blocked {
            blocked = true;
            break;
        }
    }
    assert!(blocked);
}

#[test]
fn test_drives_along_path_to_target_spot_exactly() {
    const STEP_MS: f64 = 1000.0 / 60.0;
    let terrain = TerrainMap::new();
    let spots = build_spots(&terrain);
    let mut tank = Tank::new(1, TankSide::Bot, 32.0, 32.0);
    tank.direction = Direction::Down;
    let target = 20 * N + 12;
    let start = get_tank_spot(Point {
        x: tank.x,
        y: tank.y,
    });
    let path = find_path(&spots, start, &|spot| spot.t == target);
    let mut follower = PathFollower::default();
    assert!(follower.begin(&tank, path.as_deref()));

    let mut status = FollowStatus::Moving;
    let mut ticks = 0;
    while ticks < 2000 && status == FollowStatus::Moving {
        let step = follower.step(&tank, STEP_MS);
        apply_input(&terrain, &mut tank, step.movement, STEP_MS);
        status = step.status;
        ticks += 1;
    }
    assert_eq!(status, FollowStatus::Arrived);
    let expected = spot_to_tank_pos(target);
    assert_eq!((tank.x, tank.y), (expected.x, expected.y));
}

#[test]
fn test_times_out_blocked_after_200ms_without_displacement() {
    const STEP_MS: f64 = 1000.0 / 60.0;
    let terrain = TerrainMap::new();
    let spots = build_spots(&terrain);
    let mut tank = Tank::new(1, TankSide::Player, 32.0, 32.0);
    tank.direction = Direction::Up;
    let target = 10 * N + 5;
    let start = get_tank_spot(Point {
        x: tank.x,
        y: tank.y,
    });
    let path = find_path(&spots, start, &|spot| spot.t == target);
    let mut follower = PathFollower::default();
    assert!(follower.begin(&tank, path.as_deref()));

    tank.frozen_timeout = 1000.0;
    for _ in 0..30 {
        assert_eq!(follower.step(&tank, STEP_MS).status, FollowStatus::Moving);
    }
    tank.frozen_timeout = 0.0;
    let statuses: Vec<FollowStatus> = (0..13)
        .map(|_| follower.step(&tank, STEP_MS).status)
        .collect();
    assert!(statuses[..12]
        .iter()
        .all(|status| *status == FollowStatus::Moving));
    assert_eq!(statuses[12], FollowStatus::Blocked);
}

#[test]
fn test_displacement_resets_block_accumulator() {
    let mut follower = PathFollower::default();
    let mut tank = tank(0.0, 0.0);
    assert!(follower.begin(&tank, Some(&[spot(1, 1), spot(1, 3)])));
    follower.step(&tank, 100.0);
    tank.x = 5.0;
    follower.step(&tank, 100.0);
    assert_eq!(follower.block_accumulator, 0.0);
}

#[test]
fn test_frozen_tank_resets_block_accumulator() {
    let mut follower = PathFollower::default();
    let mut tank = tank(0.0, 0.0);
    assert!(follower.begin(&tank, Some(&[spot(1, 1), spot(1, 3)])));
    follower.step(&tank, 100.0);
    tank.frozen_timeout = 50.0;
    follower.step(&tank, 200.0);
    assert_eq!(follower.block_accumulator, 0.0);
}
