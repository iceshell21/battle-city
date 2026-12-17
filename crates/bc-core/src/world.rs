//! Aggregate of one battlefield's mutable state.

use crate::entities::{Bullet, Explosion, ExplosionKind, IdAllocator, PowerUp, Tank};
use crate::map::TerrainMap;
use crate::physics::movement::{CollisionSource, TankOccupancy};
use crate::physics::rect::Rect;
use crate::types::{Point, PowerUpName, TankSide};

/// Everything that changes during one stage: terrain, tanks, bullets,
/// power-ups, explosions and the spawning bookkeeping around them.
#[derive(Debug)]
pub struct BattleWorld {
    /// Terrain layers and the eagle.
    pub terrain: TerrainMap,
    /// Tanks currently in the world, in spawn order.
    pub tanks: Vec<Tank>,
    /// Areas kept clear while tanks spawn.
    pub restricted_areas: Vec<Rect>,
    /// Bullets in flight, in creation order.
    pub bullets: Vec<Bullet>,
    /// Power-ups lying on the field.
    pub power_ups: Vec<PowerUp>,
    /// Running explosion animations.
    pub explosions: Vec<Explosion>,
    /// Identifier source for tanks.
    pub tank_ids: IdAllocator,
    /// Identifier source for bullets.
    pub bullet_ids: IdAllocator,
    /// Identifier source for power-ups.
    pub power_up_ids: IdAllocator,
    /// Identifier source for explosions.
    pub explosion_ids: IdAllocator,
}

impl Default for BattleWorld {
    fn default() -> Self {
        Self::new(TerrainMap::new())
    }
}

impl BattleWorld {
    /// Creates an empty world over the given terrain.
    pub fn new(terrain: TerrainMap) -> Self {
        tracing::debug!("creating battle world");
        Self {
            terrain,
            tanks: Vec::new(),
            restricted_areas: Vec::new(),
            bullets: Vec::new(),
            power_ups: Vec::new(),
            explosions: Vec::new(),
            tank_ids: IdAllocator::new(),
            bullet_ids: IdAllocator::new(),
            power_up_ids: IdAllocator::new(),
            explosion_ids: IdAllocator::new(),
        }
    }

    /// Adds a tank and returns its identifier.
    pub fn spawn_tank(&mut self, side: TankSide, x: f64, y: f64) -> u64 {
        let id = self.tank_ids.next_id();
        self.tanks.push(Tank::new(id, side, x, y));
        id
    }

    /// Adds a power-up and returns its identifier.
    pub fn spawn_power_up(&mut self, name: PowerUpName, x: f64, y: f64) -> u64 {
        let id = self.power_up_ids.next_id();
        self.power_ups.push(PowerUp::new(id, name, x, y));
        id
    }

    /// Adds an explosion and returns its identifier.
    pub fn spawn_explosion(&mut self, center: Point, kind: ExplosionKind) -> u64 {
        let id = self.explosion_ids.next_id();
        self.explosions.push(Explosion::new(id, center, kind));
        id
    }
}

impl CollisionSource for BattleWorld {
    fn eagle_rect(&self) -> Option<Rect> {
        self.terrain.eagle_rect()
    }

    fn collides_brick(&self, rect: Rect, threshold: f64) -> bool {
        self.terrain.collide_brick(rect, threshold)
    }

    fn collides_steel(&self, rect: Rect, threshold: f64) -> bool {
        self.terrain.collide_steel(rect, threshold)
    }

    fn collides_river(&self, rect: Rect, threshold: f64) -> bool {
        self.terrain.collide_river(rect, threshold)
    }

    fn is_snow_at(&self, x: f64, y: f64) -> bool {
        self.terrain.is_snow_at(x, y)
    }

    fn restricted_rects(&self) -> Vec<Rect> {
        self.restricted_areas.clone()
    }

    fn tanks(&self) -> Vec<TankOccupancy> {
        self.tanks.iter().map(Tank::occupancy).collect()
    }
}

#[cfg(test)]
mod tests {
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
}
