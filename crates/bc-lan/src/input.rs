//! Input relay of the LAN battle.
//!
//! The guest samples its keyboard once per logic frame and sends one byte;
//! the host reconciles that sample into the second player's virtual keys of
//! the same input manager the local keyboard drives.

use bc_core::systems::input::{InputManager, InputState, KeyCode, PlayerControls};
use bc_core::types::Direction;
use serde::{Deserialize, Serialize};

/// Direction order of the input codec, different from the tank frame order.
pub const DIRECTIONS: [Direction; 4] = [
    Direction::Up,
    Direction::Down,
    Direction::Left,
    Direction::Right,
];

/// Logical code of the remote up key.
pub const REMOTE_UP: KeyCode = KeyCode::new(1001);
/// Logical code of the remote down key.
pub const REMOTE_DOWN: KeyCode = KeyCode::new(1002);
/// Logical code of the remote left key.
pub const REMOTE_LEFT: KeyCode = KeyCode::new(1003);
/// Logical code of the remote right key.
pub const REMOTE_RIGHT: KeyCode = KeyCode::new(1004);
/// Logical code of the remote fire key.
pub const REMOTE_FIRE: KeyCode = KeyCode::new(1005);

/// Binding set of the remote player: synthetic keys no keyboard produces.
pub const REMOTE_CONTROL: PlayerControls = PlayerControls::new(
    REMOTE_UP,
    REMOTE_DOWN,
    REMOTE_LEFT,
    REMOTE_RIGHT,
    REMOTE_FIRE,
);

/// One logic frame of player input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct InputSample {
    /// Effective direction: the most recently pressed held direction key.
    pub direction: Option<Direction>,
    /// Whether the fire key is down.
    pub fire_held: bool,
    /// Whether fire was newly pressed during the frame, taps included.
    pub fire_pressed: bool,
}

/// Encodes a sample into one byte.
pub fn encode_input(sample: &InputSample) -> u8 {
    let direction = sample
        .direction
        .and_then(|direction| {
            DIRECTIONS
                .iter()
                .position(|candidate| *candidate == direction)
        })
        .map_or(0, |index| index as u8 + 1);
    direction | if sample.fire_held { 8 } else { 0 } | if sample.fire_pressed { 16 } else { 0 }
}

/// Decodes a byte; only 1-4 are accepted as a direction and higher bits are
/// ignored.
pub fn decode_input(bits: u8) -> InputSample {
    let direction = bits & 7;
    InputSample {
        direction: if (1..=4).contains(&direction) {
            DIRECTIONS.get(direction as usize - 1).copied()
        } else {
            None
        },
        fire_held: bits & 8 != 0,
        fire_pressed: bits & 16 != 0,
    }
}

/// Reads the guest's local input for one frame.
///
/// The caller must end the input tick afterwards to clear the fire edge.
pub fn sample_input(input: &InputManager, control: &PlayerControls) -> InputSample {
    let codes = control.direction_codes();
    InputSample {
        direction: input
            .last_pressed(&codes)
            .and_then(|code| control.code_to_direction(code)),
        fire_held: input.is_down(control.fire),
        fire_pressed: input.fire_pressed(control),
    }
}

/// Host input: the local manager plus the remote player's virtual keys and a
/// counter of ended logic ticks.
#[derive(Debug)]
pub struct HostInput {
    manager: InputManager,
    ticks: u64,
}

impl HostInput {
    /// Creates the input for the given binding sets.
    pub fn new(controls: &[PlayerControls]) -> Self {
        Self {
            manager: InputManager::new(controls),
            ticks: 0,
        }
    }

    /// Read access to the key state.
    pub fn manager(&self) -> &InputManager {
        &self.manager
    }

    /// Mutable access to the key state.
    pub fn manager_mut(&mut self) -> &mut InputManager {
        &mut self.manager
    }

    /// Logic ticks ended so far.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// Ends the tick and counts it.
    pub fn end_tick(&mut self) {
        self.manager.end_tick();
        self.ticks += 1;
    }

    /// Reconciles the remote sample into the synthetic control set.
    pub fn apply_remote(&mut self, sample: &InputSample) {
        self.apply_remote_control(sample, &REMOTE_CONTROL);
    }

    /// Reconciles the remote sample into a control set.
    ///
    /// Unwanted keys are released unconditionally: after a pause-resume the
    /// manager suppresses held keys and only a key-up clears the suppression.
    /// A pressed fire edge is forced by releasing and pressing again.
    pub fn apply_remote_control(&mut self, sample: &InputSample, control: &PlayerControls) {
        for (direction, code) in
            DIRECTIONS
                .iter()
                .zip([control.up, control.down, control.left, control.right])
        {
            let want = sample.direction == Some(*direction);
            if want && !self.manager.is_down(code) {
                self.manager.key_down(code);
            } else if !want {
                self.manager.key_up(code);
            }
        }
        if sample.fire_pressed {
            self.manager.key_up(control.fire);
            self.manager.key_down(control.fire);
        } else if sample.fire_held && !self.manager.is_down(control.fire) {
            self.manager.key_down(control.fire);
        }
        if !sample.fire_held {
            self.manager.key_up(control.fire);
        }
        tracing::trace!(
            direction = ?sample.direction,
            held = sample.fire_held,
            pressed = sample.fire_pressed,
            "remote input reconciled"
        );
    }
}

#[cfg(test)]
#[path = "../tests/unit/input.rs"]
mod tests;
