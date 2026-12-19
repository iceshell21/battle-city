use super::*;

#[test]
fn test_spawns_tanks_with_increasing_ids() {
    let mut world = BattleWorld::default();
    let first = world.spawn_tank(TankSide::Player, 64.0, 192.0);
    let second = world.spawn_tank(TankSide::Bot, 96.0, 0.0);
    assert_eq!((first, second), (1, 2));
    assert_eq!(world.tanks.len(), 2);
}

#[test]
fn test_keeps_independent_id_sequences() {
    let mut world = BattleWorld::default();
    let tank = world.spawn_tank(TankSide::Player, 0.0, 0.0);
    let power_up = world.spawn_power_up(PowerUpName::Star, 16.0, 16.0);
    let explosion = world.spawn_explosion(Point { x: 8.0, y: 8.0 }, ExplosionKind::Small);
    assert_eq!((tank, power_up, explosion), (1, 1, 1));
    assert_eq!(world.tank_ids.next_id(), 2);
}

#[test]
fn test_exposes_terrain_through_collision_source() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    let world = BattleWorld::new(terrain);
    assert_eq!(world.eagle_rect(), Some(Rect::new(96.0, 192.0, 16.0, 16.0)));
}

#[test]
fn test_reports_restricted_areas() {
    let mut world = BattleWorld::default();
    world.restricted_areas.push(Rect::new(0.0, 0.0, 16.0, 16.0));
    assert_eq!(
        world.restricted_rects(),
        vec![Rect::new(0.0, 0.0, 16.0, 16.0)]
    );
}

#[test]
fn test_reports_tank_occupancies() {
    let mut world = BattleWorld::default();
    let id = world.spawn_tank(TankSide::Bot, 32.0, 48.0);
    let occupations = world.tanks();
    assert_eq!(occupations.len(), 1);
    assert_eq!(occupations[0].id, id);
}

#[test]
fn test_spawns_flicker_with_its_tank() {
    let mut world = BattleWorld::default();
    let flicker = world.spawn_flicker(TankSide::Bot, 96.0, 0.0, 1.0);
    assert_eq!(flicker, 1);
    assert_eq!(world.flickers.len(), 1);
    assert_eq!(world.flickers[0].tank.id, 1);
    assert!(world.tanks.is_empty());
}

#[test]
fn test_spawns_score_popup() {
    let mut world = BattleWorld::default();
    let id = world.spawn_score_popup(500, 16.0, 32.0, 0.0);
    assert_eq!(id, 1);
    assert_eq!(world.score_popups[0].score, 500);
    assert!(world.score_popups[0].visible());
}
