//! Keyboard adapter: physical Bevy keys to logical core key codes.
//!
//! The core never sees Bevy key names; this module assigns one stable logical
//! number per supported physical key position (layout independent, like a scan
//! code), keeps the default player bindings and feeds press/release events into
//! the core [`InputManager`].

use bc_core::systems::input::{InputManager, InputState, KeyCode as LogicalKey, PlayerControls};
use bevy::input::keyboard::{KeyCode as PhysicalKey, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::window::WindowFocused;

/// Logical code of `W`.
const KEY_W: LogicalKey = LogicalKey::new(1);
/// Logical code of `S`.
const KEY_S: LogicalKey = LogicalKey::new(2);
/// Logical code of `A`.
const KEY_A: LogicalKey = LogicalKey::new(3);
/// Logical code of `D`.
const KEY_D: LogicalKey = LogicalKey::new(4);
/// Logical code of `J`.
const KEY_J: LogicalKey = LogicalKey::new(5);
/// Logical code of the up arrow.
const KEY_UP: LogicalKey = LogicalKey::new(6);
/// Logical code of the down arrow.
const KEY_DOWN: LogicalKey = LogicalKey::new(7);
/// Logical code of the left arrow.
const KEY_LEFT: LogicalKey = LogicalKey::new(8);
/// Logical code of the right arrow.
const KEY_RIGHT: LogicalKey = LogicalKey::new(9);
/// Logical code of `/`.
const KEY_SLASH: LogicalKey = LogicalKey::new(10);

/// Supported physical keys and their logical identifiers.
///
/// Unsupported keys are not tracked: no query includes them, so behavior is
/// unchanged (the original tracks them but can only observe them through
/// bindings).
const KEY_MAP: &[(PhysicalKey, LogicalKey)] = &[
    (PhysicalKey::KeyW, KEY_W),
    (PhysicalKey::KeyS, KEY_S),
    (PhysicalKey::KeyA, KEY_A),
    (PhysicalKey::KeyD, KEY_D),
    (PhysicalKey::KeyJ, KEY_J),
    (PhysicalKey::ArrowUp, KEY_UP),
    (PhysicalKey::ArrowDown, KEY_DOWN),
    (PhysicalKey::ArrowLeft, KEY_LEFT),
    (PhysicalKey::ArrowRight, KEY_RIGHT),
    (PhysicalKey::Slash, KEY_SLASH),
];

/// Logical identifier of a physical key, if the adapter supports it.
pub fn logical_key(physical: PhysicalKey) -> Option<LogicalKey> {
    KEY_MAP
        .iter()
        .find(|(key, _)| *key == physical)
        .map(|(_, logical)| *logical)
}

/// Default Player 1 bindings: W/A/S/D move, J fires.
pub const PLAYER_1_CONTROLS: PlayerControls =
    PlayerControls::new(KEY_W, KEY_S, KEY_A, KEY_D, KEY_J);

/// Default Player 2 bindings: arrow keys move, `/` fires.
pub const PLAYER_2_CONTROLS: PlayerControls =
    PlayerControls::new(KEY_UP, KEY_DOWN, KEY_LEFT, KEY_RIGHT, KEY_SLASH);

/// Keyboard state and bindings of both players.
#[derive(Resource, Debug)]
pub struct PlayerInput {
    manager: InputManager,
    controls: [PlayerControls; 2],
}

impl PlayerInput {
    /// Creates the input state from the two player bindings.
    pub fn new(controls: [PlayerControls; 2]) -> Self {
        Self {
            manager: InputManager::new(&controls),
            controls,
        }
    }

    /// Bindings of one player.
    pub fn controls(&self, player: usize) -> Option<&PlayerControls> {
        self.controls.get(player)
    }

    /// Read access to the key state.
    pub fn manager(&self) -> &InputManager {
        &self.manager
    }

    /// Mutable access to the key state.
    pub fn manager_mut(&mut self) -> &mut InputManager {
        &mut self.manager
    }

    /// Ends the tick, clearing press edges and activity.
    pub fn end_tick(&mut self) {
        self.manager.end_tick();
    }

    /// Suspends every held key until it is released, e.g. on resume.
    pub fn release_all(&mut self) {
        self.manager.release_all();
    }

    /// Discards all state including suppression, e.g. on focus loss.
    pub fn clear(&mut self) {
        self.manager.clear();
    }
}

impl Default for PlayerInput {
    fn default() -> Self {
        Self::new([PLAYER_1_CONTROLS, PLAYER_2_CONTROLS])
    }
}

/// Feeds keyboard messages into the input manager.
fn read_keyboard(mut input: ResMut<PlayerInput>, mut keys: MessageReader<KeyboardInput>) {
    for key in keys.read() {
        let Some(code) = logical_key(key.key_code) else {
            continue;
        };
        match key.state {
            ButtonState::Pressed => input.manager.key_down(code),
            ButtonState::Released => input.manager.key_up(code),
        }
    }
}

/// Clears all input when the window loses focus.
fn clear_on_focus_loss(mut input: ResMut<PlayerInput>, mut focus: MessageReader<WindowFocused>) {
    for event in focus.read() {
        if !event.focused {
            input.clear();
        }
    }
}

/// Ends the input tick after every fixed logic step.
///
/// The future core step of the battle loop must be ordered before this system.
fn end_input_tick(mut input: ResMut<PlayerInput>) {
    input.end_tick();
}

/// Input adapter plugin.
#[derive(Debug, Clone, Copy, Default)]
pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<KeyboardInput>()
            .add_message::<WindowFocused>()
            .init_resource::<PlayerInput>()
            .add_systems(PreUpdate, (read_keyboard, clear_on_focus_loss).chain())
            .add_systems(FixedUpdate, end_input_tick);
    }
}

#[cfg(test)]
#[path = "../tests/unit/input.rs"]
mod tests;
