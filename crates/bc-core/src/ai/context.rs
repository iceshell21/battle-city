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
/// The collections are references, not copies, so a controller called later
/// in the tick sees bullets fired and power-ups consumed earlier. `players`
/// holds the placed tank id per player slot (`None` when absent) and
/// `pilots` who drives each slot.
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
    pub restricted_areas: &'a [Rect],
    /// Cached spot passability map.
    pub spots: &'a [Spot],
    /// The single random stream of the session.
    pub random: &'a mut SeededRng,
    /// Stage logical time at the start of the tick, in milliseconds.
    pub time: f64,
    /// 1-based stage number.
    pub stage_number: u32,
    /// Placed tank id per player slot.
    pub players: &'a [Option<u64>],
    /// Driver of each player slot.
    pub pilots: &'a [Pilot],
}

impl AIContext<'_> {
    /// Collision view over the current terrain, tanks and spawn areas.
    pub fn world(&self) -> SceneWorld<'_> {
        SceneWorld {
            terrain: self.terrain,
            tanks: self.tanks,
            restricted: self.restricted_areas.to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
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
        let players = vec![Some(1)];
        let pilots = vec![Pilot::Human];
        let context = AIContext {
            terrain: &terrain,
            tanks: &tanks,
            bullets: &bullets,
            power_ups: &power_ups,
            restricted_areas: &restricted,
            spots: &spots,
            random: &mut rng,
            time: 10.0,
            stage_number: 2,
            players: &players,
            pilots: &pilots,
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
}
