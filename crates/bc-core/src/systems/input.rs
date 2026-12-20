//! Translation of held keys into tank-level move intents.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::entities::Tank;
use crate::types::{Direction, Input};

/// Opaque logical key identifier assigned by the presentation adapter.
///
/// The core never sees physical keyboard names; the adapter maps its own
/// keys to these identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

/// Stateful keyboard tracker behind [`InputState`].
///
/// Records pressed keys in press order, fire edges, keys suppressed by a
/// release-all and per-tick activity. It is driven by the presentation adapter
/// with logical key codes and contains no platform event handling.
#[derive(Debug, Default, Clone)]
pub struct InputManager {
    down: BTreeSet<KeyCode>,
    order: Vec<KeyCode>,
    fire_pressed_since: BTreeSet<KeyCode>,
    suppressed: BTreeSet<KeyCode>,
    touched_since: BTreeSet<KeyCode>,
    handled: BTreeSet<KeyCode>,
}

impl InputManager {
    /// Creates a manager for the given player bindings.
    ///
    /// Every bound code is handled (the adapter may consume those keys for the
    /// game); with no controls no code is handled.
    pub fn new(controls: &[PlayerControls]) -> Self {
        let mut handled = BTreeSet::new();
        for control in controls {
            handled.extend(control.all_codes());
        }
        Self {
            handled,
            ..Self::default()
        }
    }

    /// Records a key-down event.
    ///
    /// A code already down (auto-repeat) or suppressed by a release-all only
    /// marks activity: it does not become down again and produces no fire edge.
    pub fn key_down(&mut self, code: KeyCode) {
        self.touched_since.insert(code);
        if self.down.contains(&code) || self.suppressed.contains(&code) {
            return;
        }
        self.down.insert(code);
        self.order.push(code);
        self.fire_pressed_since.insert(code);
    }

    /// Records a key-up event and ends any suppression of the code.
    pub fn key_up(&mut self, code: KeyCode) {
        self.down.remove(&code);
        self.suppressed.remove(&code);
        self.order.retain(|held| *held != code);
    }

    /// Suspends every held key until it is released.
    ///
    /// Used when resuming from pause: a key still physically held acts as
    /// released, so it produces no direction, fire or held-fire.
    pub fn release_all(&mut self) {
        tracing::trace!(held = self.down.len(), "input released");
        self.suppressed.extend(self.down.iter().copied());
        self.down.clear();
        self.order.clear();
        self.fire_pressed_since.clear();
        self.touched_since.clear();
    }

    /// Discards all state including suppression, e.g. on focus loss.
    pub fn clear(&mut self) {
        tracing::trace!(suppressed = self.suppressed.len(), "input cleared");
        self.down.clear();
        self.order.clear();
        self.fire_pressed_since.clear();
        self.suppressed.clear();
        self.touched_since.clear();
    }

    /// Whether the code is logically down (suppressed keys excluded).
    pub fn is_down(&self, code: KeyCode) -> bool {
        self.down.contains(&code)
    }

    /// Whether the code is in the handled set.
    pub fn is_handled(&self, code: KeyCode) -> bool {
        self.handled.contains(&code)
    }
}

impl InputState for InputManager {
    fn last_pressed(&self, codes: &[KeyCode]) -> Option<KeyCode> {
        self.order
            .iter()
            .rev()
            .find(|code| codes.contains(code))
            .copied()
    }

    fn consume_fire(&self, code: KeyCode) -> bool {
        self.down.contains(&code) || self.fire_pressed_since.contains(&code)
    }

    fn fire_pressed(&self, controls: &PlayerControls) -> bool {
        self.fire_pressed_since.contains(&controls.fire)
    }

    fn touched(&self, controls: &PlayerControls) -> bool {
        controls
            .all_codes()
            .iter()
            .any(|code| self.touched_since.contains(code))
    }

    fn held(&self, controls: &PlayerControls) -> bool {
        controls
            .all_codes()
            .iter()
            .any(|code| self.down.contains(code) || self.suppressed.contains(code))
    }

    fn end_tick(&mut self) {
        self.fire_pressed_since.clear();
        self.touched_since.clear();
    }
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
