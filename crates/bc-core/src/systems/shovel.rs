//! Shovel power-up: temporary steel walls around the eagle.

use crate::constants::{
    BLOCK_SIZE, SHOVEL_BLINK_INTERVAL, SHOVEL_BLINK_TIMES, SHOVEL_STEEL_DURATION,
};
use crate::entities::Tank;
use crate::map::{ShovelTarget, TerrainMap};
use crate::physics::rect::Rect;

/// Phase of the shovel power-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShovelPhase {
    /// No shovel active.
    #[default]
    None,
    /// Walls are steel and the long timer runs.
    Steel,
    /// Walls alternate steel/brick until the blink budget ends.
    Blink,
}

/// State machine of the shovel power-up.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShovelState {
    phase: ShovelPhase,
    timer: f64,
    steel_shown: bool,
    blink_toggles: u32,
}

/// Excluded rects for the wall conversion: the eagle and every live tank.
pub fn shovel_excludes(terrain: &TerrainMap, tanks: &[Tank]) -> Vec<Rect> {
    let mut excludes = Vec::new();
    if let Some(eagle) = terrain.eagle() {
        excludes.push(Rect::new(eagle.x, eagle.y, BLOCK_SIZE, BLOCK_SIZE));
    }
    for tank in tanks {
        if tank.alive {
            excludes.push(tank.rect());
        }
    }
    excludes
}

impl ShovelState {
    /// Current phase.
    pub fn phase(&self) -> ShovelPhase {
        self.phase
    }

    /// Milliseconds left in the current phase.
    pub fn timer(&self) -> f64 {
        self.timer
    }

    /// Whether the walls are currently drawn as steel.
    pub fn steel_shown(&self) -> bool {
        self.steel_shown
    }

    /// Number of blink conversions performed so far.
    pub fn blink_toggles(&self) -> u32 {
        self.blink_toggles
    }

    /// Starts (or restarts) the shovel sequence: immediate steel walls.
    pub fn start(&mut self, terrain: &mut TerrainMap, excludes: &[Rect]) {
        terrain.shovel_convert(ShovelTarget::Steel, excludes);
        self.phase = ShovelPhase::Steel;
        self.timer = SHOVEL_STEEL_DURATION;
        self.steel_shown = true;
        self.blink_toggles = 0;
        tracing::debug!("shovel started, walls converted to steel");
    }

    /// Advances the state machine by one tick.
    ///
    /// The steel phase expires into a blink phase without toggling. Each blink
    /// expiry flips the wall material and counts one toggle; after twice the
    /// blink count the walls are brick and the phase returns to none.
    pub fn update(&mut self, terrain: &mut TerrainMap, excludes: &[Rect], delta: f64) {
        if self.phase == ShovelPhase::None {
            return;
        }
        self.timer -= delta;
        if self.timer > 0.0 {
            return;
        }
        if self.phase == ShovelPhase::Steel {
            self.phase = ShovelPhase::Blink;
            self.timer = SHOVEL_BLINK_INTERVAL;
            tracing::debug!("shovel entered blink phase");
            return;
        }
        self.steel_shown = !self.steel_shown;
        let target = if self.steel_shown {
            ShovelTarget::Steel
        } else {
            ShovelTarget::Brick
        };
        terrain.shovel_convert(target, excludes);
        self.blink_toggles += 1;
        self.timer = SHOVEL_BLINK_INTERVAL;
        tracing::debug!(
            toggles = self.blink_toggles,
            ?target,
            "shovel blink toggled"
        );
        if self.blink_toggles >= SHOVEL_BLINK_TIMES * 2 {
            terrain.shovel_convert(ShovelTarget::Brick, excludes);
            self.phase = ShovelPhase::None;
            tracing::debug!("shovel finished, walls are brick");
        }
    }
}

#[cfg(test)]
mod tests {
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
}
