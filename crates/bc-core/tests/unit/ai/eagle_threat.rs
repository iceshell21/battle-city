use super::*;
use crate::ai::spots::build_spots;
use crate::types::TankSide;

fn terrain_with_eagle() -> TerrainMap {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    terrain
}

#[test]
fn test_fire_spots_require_eagle() {
    let terrain = TerrainMap::new();
    let spots = build_spots(&terrain);
    assert!(eagle_fire_spots(&terrain, &spots).is_empty());
}

#[test]
fn test_fire_spots_include_lane_above_eagle() {
    let terrain = terrain_with_eagle();
    let spots = build_spots(&terrain);
    let fire_spots = eagle_fire_spots(&terrain, &spots);
    assert!(fire_spots.contains(&(23 * N + 13)));
}

#[test]
fn test_fire_spots_empty_when_broken() {
    let mut terrain = terrain_with_eagle();
    terrain.destroy_eagle();
    let spots = build_spots(&terrain);
    assert!(eagle_fire_spots(&terrain, &spots).is_empty());
}

#[test]
fn test_reach_steps_start_at_zero_and_spread() {
    let terrain = terrain_with_eagle();
    let spots = build_spots(&terrain);
    let steps = eagle_reach_steps(&terrain, &spots);
    for t in eagle_fire_spots(&terrain, &spots) {
        assert_eq!(steps[t], 0);
    }
    assert!(steps.contains(&1));
    assert_eq!(steps[0], -1);
}

#[test]
fn test_reach_time_uses_move_speed() {
    let terrain = terrain_with_eagle();
    let spots = build_spots(&terrain);
    let steps = eagle_reach_steps(&terrain, &spots);

    let fire_spot = eagle_fire_spots(&terrain, &spots)[0];
    let position = spot_to_tank_pos(fire_spot);
    let mut bot = Tank::new(1, TankSide::Bot, position.x, position.y);
    bot.level = crate::types::TankLevel::Basic;
    assert_eq!(eagle_reach_time(&bot, &steps), 0.0);

    let one_step = (0..N * N)
        .find(|&t| steps[t] == 1)
        .expect("a spot one step away exists");
    let position = spot_to_tank_pos(one_step);
    bot.x = position.x;
    bot.y = position.y;
    assert_eq!(
        eagle_reach_time(&bot, &steps),
        8.0 / move_speed(bot.stats())
    );

    bot.x = -8.0;
    bot.y = -8.0;
    assert!(eagle_reach_time(&bot, &steps).is_infinite());
}
