//! Translation of held keys into tank-level move intents.

use crate::entities::Tank;
use crate::types::{Direction, Input};

/// Opaque logical key identifier assigned by the presentation adapter.
///
/// The core never sees physical keyboard names; the adapter maps its own
/// keys to these identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyCode(u32);

impl KeyCode {
    /// Wraps a raw adapter key identifier.
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    /// The raw adapter identifier.
    pub const fn raw(self) -> u32 {
        self.0
    }
}

/// Key binding of one player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerControls {
    /// Key that moves up.
    pub up: KeyCode,
    /// Key that moves down.
    pub down: KeyCode,
    /// Key that moves left.
    pub left: KeyCode,
    /// Key that moves right.
    pub right: KeyCode,
    /// Key that fires.
    pub fire: KeyCode,
}

impl PlayerControls {
    /// Creates a binding from five key codes.
    pub const fn new(
        up: KeyCode,
        down: KeyCode,
        left: KeyCode,
        right: KeyCode,
        fire: KeyCode,
    ) -> Self {
        Self {
            up,
            down,
            left,
            right,
            fire,
        }
    }

    /// The four direction codes in canonical up, down, left, right order.
    pub const fn direction_codes(&self) -> [KeyCode; 4] {
        [self.up, self.down, self.left, self.right]
    }

    /// All five bound codes: the four directions then fire.
    pub const fn all_codes(&self) -> [KeyCode; 5] {
        [self.up, self.down, self.left, self.right, self.fire]
    }

    /// Maps a key code back to a direction, checked in canonical order.
    pub fn code_to_direction(&self, code: KeyCode) -> Option<Direction> {
        if code == self.up {
            Some(Direction::Up)
        } else if code == self.down {
            Some(Direction::Down)
        } else if code == self.left {
            Some(Direction::Left)
        } else if code == self.right {
            Some(Direction::Right)
        } else {
            None
        }
    }
}

/// Minimal key state needed to drive a player tank.
pub trait InputState {
    /// Most recently pressed of `codes` that is still held.
    fn last_pressed(&self, codes: &[KeyCode]) -> Option<KeyCode>;
    /// Whether fire is requested: held or newly pressed since the last tick.
    fn consume_fire(&self, code: KeyCode) -> bool;
    /// Whether the fire key was newly pressed since the last tick (edge only).
    fn fire_pressed(&self, controls: &PlayerControls) -> bool;
    /// Whether any bound key of `controls` was pressed since the last tick.
    fn touched(&self, controls: &PlayerControls) -> bool;
    /// Whether any bound key of `controls` is physically held.
    ///
    /// Unlike [`InputState::last_pressed`], this includes keys suppressed
    /// after a release-all, so holding a key through a pause still counts.
    fn held(&self, controls: &PlayerControls) -> bool;
    /// Clears tick-scoped edges; called once per logic step.
    fn end_tick(&mut self);
}

/// Translates the held direction keys of a player into a move intent.
///
/// The most recently pressed still-held direction key wins. A key pointing
/// away from the current facing turns the tank; the facing key drives
/// forward; no held key means stop (`None`).
pub fn player_intent(
    input: &dyn InputState,
    controls: &PlayerControls,
    tank: &Tank,
) -> Option<Input> {
    let Some(code) = input.last_pressed(&controls.direction_codes()) else {
        tracing::trace!(tank_id = tank.id, "no direction key held, stop intent");
        return None;
    };
    let Some(direction) = controls.code_to_direction(code) else {
        tracing::trace!(
            tank_id = tank.id,
            code = code.raw(),
            "held key is not a direction, stop intent"
        );
        return None;
    };
    let intent = if direction != tank.direction {
        Input::Turn { direction }
    } else {
        Input::Forward { max_distance: None }
    };
    tracing::trace!(
        tank_id = tank.id,
        ?direction,
        ?intent,
        "player intent produced"
    );
    Some(intent)
}

/// Keyboard-driven controller for one player tank.
pub struct KeyboardController<'a> {
    input: &'a dyn InputState,
    controls: &'a PlayerControls,
}

impl<'a> KeyboardController<'a> {
    /// Binds a controller to a key state and a player binding.
    pub fn new(input: &'a dyn InputState, controls: &'a PlayerControls) -> Self {
        Self { input, controls }
    }

    /// Move intent for a tank this tick.
    pub fn movement(&self, tank: &Tank) -> Option<Input> {
        player_intent(self.input, self.controls, tank)
    }

    /// Fire signal for this tick: held or newly pressed.
    pub fn fire(&self) -> bool {
        let requested = self.input.consume_fire(self.controls.fire);
        tracing::trace!(requested, "fire signal read");
        requested
    }
}

#[cfg(test)]
#[path = "../../tests/unit/systems/input.rs"]
mod tests;
