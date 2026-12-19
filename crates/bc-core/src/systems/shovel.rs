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
#[path = "../../tests/unit/systems/shovel.rs"]
mod tests;
