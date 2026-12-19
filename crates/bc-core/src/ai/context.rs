//! Per-tick AI input bundle and the collision view it exposes.

use crate::ai::spots::Spot;
use crate::entities::{Bullet, PowerUp, Tank};
use crate::map::TerrainMap;
use crate::physics::movement::{CollisionSource, TankOccupancy};
use crate::physics::rect::Rect;
use crate::rng::SeededRng;
use crate::session::Pilot;

/// Read-only collision view of the battlefield for one tick.
#[derive(Debug)]
pub struct SceneWorld<'a> {
    /// Terrain layers and the eagle.
    pub terrain: &'a TerrainMap,
    /// Tanks in spawn order.
    pub tanks: &'a [Tank],
    /// Cells kept clear by active spawn animations.
    pub restricted: Vec<Rect>,
}

impl CollisionSource for SceneWorld<'_> {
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
        self.restricted.clone()
    }

    fn tanks(&self) -> Vec<TankOccupancy> {
        self.tanks.iter().map(Tank::occupancy).collect()
    }
}

/// Everything a brain may read or draw during one tick.
///
/// Terrain, tanks, bullets, power-ups and spots are borrowed from the scene,
/// so a controller called later in the tick sees bullets fired and power-ups
/// consumed earlier. The per-slot `players`/`pilots` views and the restricted
/// areas are computed each tick and therefore owned by the context.
#[derive(Debug)]
pub struct AIContext<'a> {
    /// Terrain layers and the eagle.
    pub terrain: &'a TerrainMap,
    /// Tanks in spawn order.
    pub tanks: &'a [Tank],
    /// Bullets in flight.
    pub bullets: &'a [Bullet],
    /// Power-ups on the field.
    pub power_ups: &'a [PowerUp],
    /// Cells kept clear by active spawn animations.
    pub restricted_areas: Vec<Rect>,
    /// Cached spot passability map.
    pub spots: &'a [Spot],
    /// The single random stream of the session.
    pub random: &'a mut SeededRng,
    /// Stage logical time at the start of the tick, in milliseconds.
    pub time: f64,
    /// 1-based stage number.
    pub stage_number: u32,
    /// Placed tank id per player slot.
    pub players: Vec<Option<u64>>,
    /// Driver of each player slot.
    pub pilots: Vec<Pilot>,
}

impl AIContext<'_> {
    /// Collision view over the current terrain, tanks and spawn areas.
    pub fn world(&self) -> SceneWorld<'_> {
        SceneWorld {
            terrain: self.terrain,
            tanks: self.tanks,
            restricted: self.restricted_areas.clone(),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ai/context.rs"]
mod tests;
