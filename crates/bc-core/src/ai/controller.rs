//! Tank controller contract shared by keyboard, bot and teammate drivers.

use crate::entities::Tank;
use crate::systems::input::KeyboardController;
use crate::types::Input;

use super::context::AIContext;

/// One tick of driver output, recorded for debugging.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TankIntent {
    /// Movement intent; `None` means the direction keys were released.
    pub movement: Option<Input>,
    /// Whether fire was requested.
    pub fire: bool,
}

/// Something that drives one tank: a keyboard, a bot brain or a teammate
/// brain.
///
/// The scene calls [`TankController::movement`], applies the movement,
/// decays the tank timers and only then calls [`TankController::fire`], so a
/// fire decision sees the direction and position after this tick's move.
/// Controllers are stateful across ticks.
pub trait TankController {
    /// Movement intent of this tick.
    fn movement(&mut self, tank: &Tank, context: &mut AIContext<'_>, delta: f64) -> Option<Input>;
    /// Whether fire is requested this tick.
    fn fire(&mut self, tank: &Tank, context: &mut AIContext<'_>, delta: f64) -> bool;

    /// Called when a bullet of this controller hit the eagle or its guard
    /// wall. Brains react to it; most controllers ignore it.
    fn on_base_hit(&mut self) {}
}

impl TankController for KeyboardController<'_> {
    fn movement(
        &mut self,
        tank: &Tank,
        _context: &mut AIContext<'_>,
        _delta: f64,
    ) -> Option<Input> {
        KeyboardController::movement(self, tank)
    }

    fn fire(&mut self, _tank: &Tank, _context: &mut AIContext<'_>, _delta: f64) -> bool {
        KeyboardController::fire(self)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ai/controller.rs"]
mod tests;
