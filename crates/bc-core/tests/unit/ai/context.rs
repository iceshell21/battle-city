use super::*;
use crate::types::{Point, TankSide};

#[test]
fn test_context_exposes_collections() {
    let terrain = TerrainMap::new();
    let tanks = vec![Tank::new(1, TankSide::Player, 0.0, 0.0)];
    let bullets = Vec::new();
    let power_ups = Vec::new();
    let restricted = vec![Rect::new(0.0, 0.0, 16.0, 16.0)];
    let spots = Vec::new();
    let mut rng = SeededRng::new(1);
    let context = AIContext {
        terrain: &terrain,
        tanks: &tanks,
        bullets: &bullets,
        power_ups: &power_ups,
        restricted_areas: restricted.clone(),
        spots: &spots,
        random: &mut rng,
        time: 10.0,
        stage_number: 2,
        players: vec![Some(1)],
        pilots: vec![Pilot::Human],
    };

    assert_eq!(context.tanks.len(), 1);
    assert_eq!(context.players[0], Some(1));
    assert_eq!(context.pilots[0], Pilot::Human);
    assert_eq!(context.world().restricted_rects(), restricted);
    assert_eq!(context.world().tanks()[0].id, 1);
    let first = context.random.next_f64();
    assert_eq!(first, SeededRng::new(1).next_f64());
}

#[test]
fn test_world_reports_terrain() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    let world = SceneWorld {
        terrain: &terrain,
        tanks: &[],
        restricted: Vec::new(),
    };
    assert_eq!(world.eagle_rect(), Some(Rect::new(96.0, 192.0, 16.0, 16.0)));
}
