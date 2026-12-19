//! Aggregate of one battlefield's mutable state.

use crate::entities::{
    Bullet, Explosion, ExplosionKind, Flicker, IdAllocator, PowerUp, ScorePopup, Tank,
};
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
    /// Spawn-star animations holding tanks that are not on the field yet.
    pub flickers: Vec<Flicker>,
    /// Floating score numbers.
    pub score_popups: Vec<ScorePopup>,
    /// Identifier source for tanks.
    pub tank_ids: IdAllocator,
    /// Identifier source for bullets.
    pub bullet_ids: IdAllocator,
    /// Identifier source for power-ups.
    pub power_up_ids: IdAllocator,
    /// Identifier source for explosions.
    pub explosion_ids: IdAllocator,
    /// Identifier source for spawn flickers.
    pub flicker_ids: IdAllocator,
    /// Identifier source for score popups.
    pub score_popup_ids: IdAllocator,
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
            flickers: Vec::new(),
            score_popups: Vec::new(),
            tank_ids: IdAllocator::new(),
            bullet_ids: IdAllocator::new(),
            power_up_ids: IdAllocator::new(),
            explosion_ids: IdAllocator::new(),
            flicker_ids: IdAllocator::new(),
            score_popup_ids: IdAllocator::new(),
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

    /// Adds a spawn flicker for a new tank and returns the flicker identifier.
    pub fn spawn_flicker(&mut self, side: TankSide, x: f64, y: f64, speed: f64) -> u64 {
        let tank_id = self.tank_ids.next_id();
        let flicker_id = self.flicker_ids.next_id();
        self.flickers.push(Flicker::with_speed(
            flicker_id,
            Tank::new(tank_id, side, x, y),
            speed,
        ));
        flicker_id
    }

    /// Adds a score popup and returns its identifier.
    pub fn spawn_score_popup(&mut self, score: u32, x: f64, y: f64, delay: f64) -> u64 {
        let id = self.score_popup_ids.next_id();
        self.score_popups
            .push(ScorePopup::new(id, score, x, y, delay));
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
#[path = "../tests/unit/world.rs"]
mod tests;
