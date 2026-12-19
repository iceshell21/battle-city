use super::*;
use crate::types::{Point, TankSide};

fn terrain_with_eagle() -> TerrainMap {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    terrain
}

fn start(state: &mut ShovelState, terrain: &mut TerrainMap) {
    let excludes = shovel_excludes(terrain, &[]);
    state.start(terrain, &excludes);
}

#[test]
fn test_start_converts_wall_to_steel() {
    let mut terrain = terrain_with_eagle();
    terrain.set_brick(48, 22, true);
    let mut state = ShovelState::default();
    start(&mut state, &mut terrain);

    assert_eq!(state.phase(), ShovelPhase::Steel);
    assert_eq!(state.timer(), SHOVEL_STEEL_DURATION);
    assert!(state.steel_shown());
    assert_eq!(state.blink_toggles(), 0);
    assert!(terrain.steel_at(24, 11));
    assert!(!terrain.brick_at(48, 22));
}

#[test]
fn test_steel_expiry_enters_blink_without_toggle() {
    let mut terrain = terrain_with_eagle();
    let mut state = ShovelState::default();
    start(&mut state, &mut terrain);
    let excludes = shovel_excludes(&terrain, &[]);
    state.update(&mut terrain, &excludes, SHOVEL_STEEL_DURATION);

    assert_eq!(state.phase(), ShovelPhase::Blink);
    assert_eq!(state.timer(), SHOVEL_BLINK_INTERVAL);
    assert!(state.steel_shown());
    assert_eq!(state.blink_toggles(), 0);
}

#[test]
fn test_blink_toggles_material() {
    let mut terrain = terrain_with_eagle();
    let mut state = ShovelState::default();
    start(&mut state, &mut terrain);
    let excludes = shovel_excludes(&terrain, &[]);
    state.update(&mut terrain, &excludes, SHOVEL_STEEL_DURATION);

    state.update(&mut terrain, &excludes, SHOVEL_BLINK_INTERVAL);
    assert!(!state.steel_shown());
    assert_eq!(state.blink_toggles(), 1);
    assert!(terrain.brick_at(48, 22));

    state.update(&mut terrain, &excludes, SHOVEL_BLINK_INTERVAL);
    assert!(state.steel_shown());
    assert_eq!(state.blink_toggles(), 2);
    assert!(terrain.steel_at(24, 11));
}

#[test]
fn test_finishes_as_brick_after_twelve_toggles() {
    let mut terrain = terrain_with_eagle();
    let mut state = ShovelState::default();
    start(&mut state, &mut terrain);
    let excludes = shovel_excludes(&terrain, &[]);
    state.update(&mut terrain, &excludes, SHOVEL_STEEL_DURATION);
    for _ in 0..(SHOVEL_BLINK_TIMES * 2) {
        state.update(&mut terrain, &excludes, SHOVEL_BLINK_INTERVAL);
    }
    assert_eq!(state.phase(), ShovelPhase::None);
    assert!(terrain.brick_at(48, 22));
    assert!(!terrain.steel_at(24, 11));
}

#[test]
fn test_restart_resets_sequence() {
    let mut terrain = terrain_with_eagle();
    let mut state = ShovelState::default();
    start(&mut state, &mut terrain);
    let excludes = shovel_excludes(&terrain, &[]);
    state.update(&mut terrain, &excludes, SHOVEL_STEEL_DURATION);
    state.update(&mut terrain, &excludes, SHOVEL_BLINK_INTERVAL);
    assert_eq!(state.blink_toggles(), 1);

    start(&mut state, &mut terrain);
    assert_eq!(state.phase(), ShovelPhase::Steel);
    assert_eq!(state.timer(), SHOVEL_STEEL_DURATION);
    assert_eq!(state.blink_toggles(), 0);
    assert!(state.steel_shown());
}

#[test]
fn test_excludes_cover_eagle_and_live_tanks() {
    let mut terrain = terrain_with_eagle();
    let mut live = Tank::new(1, TankSide::Player, 88.0, 192.0);
    live.alive = true;
    let mut dead = Tank::new(2, TankSide::Bot, 50.0, 50.0);
    dead.alive = false;
    let excludes = shovel_excludes(&terrain, &[live, dead]);
    assert_eq!(excludes.len(), 2);
    assert_eq!(excludes[0], Rect::new(96.0, 192.0, 16.0, 16.0));
    assert_eq!(excludes[1], Rect::new(88.0, 192.0, 16.0, 16.0));

    let mut state = ShovelState::default();
    state.start(&mut terrain, &excludes);
    assert!(!terrain.steel_at(24, 11));
}

#[test]
fn test_update_without_pickup_does_nothing() {
    let mut terrain = terrain_with_eagle();
    let mut state = ShovelState::default();
    let excludes = shovel_excludes(&terrain, &[]);
    state.update(&mut terrain, &excludes, 1_000_000.0);
    assert_eq!(state.phase(), ShovelPhase::None);
    assert!(!terrain.steel_at(24, 11));
}
