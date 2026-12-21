//! Keyboard adapter: physical Bevy keys to logical core key codes.
//!
//! The core never sees Bevy key names; this module assigns one stable logical
//! number per supported physical key position (layout independent, like a scan
//! code), keeps the player bindings (persisted as RON) and feeds press/release
//! events into the core [`InputManager`]. It also owns the pause toggle.

use std::collections::BTreeSet;
use std::path::Path;

use bc_core::systems::input::{InputManager, InputState, KeyCode as LogicalKey, PlayerControls};
use bc_core::types::SoundName;
use bevy::input::keyboard::{KeyCode as PhysicalKey, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::window::WindowFocused;
use serde::{Deserialize, Serialize};

use crate::audio::AudioManager;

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

/// Physical key of a logical code, if the adapter supports it.
pub fn physical_key(logical: LogicalKey) -> Option<PhysicalKey> {
    KEY_MAP
        .iter()
        .find(|(_, code)| *code == logical)
        .map(|(key, _)| *key)
}

/// Compact display name of a physical key, like the original key labels.
pub fn key_label(key: PhysicalKey) -> String {
    match key {
        PhysicalKey::KeyW => String::from("w"),
        PhysicalKey::KeyS => String::from("s"),
        PhysicalKey::KeyA => String::from("a"),
        PhysicalKey::KeyD => String::from("d"),
        PhysicalKey::KeyJ => String::from("j"),
        PhysicalKey::ArrowUp => String::from("↑"),
        PhysicalKey::ArrowDown => String::from("↓"),
        PhysicalKey::ArrowLeft => String::from("←"),
        PhysicalKey::ArrowRight => String::from("→"),
        PhysicalKey::Slash => String::from("/"),
        PhysicalKey::Escape => String::from("esc"),
        PhysicalKey::Enter => String::from("enter"),
        PhysicalKey::Space => String::from("space"),
        PhysicalKey::ShiftLeft => String::from("lshift"),
        PhysicalKey::ShiftRight => String::from("rshift"),
        other => format!("{other:?}").to_lowercase(),
    }
}

/// Default Player 1 bindings: W/A/S/D move, J fires.
pub const PLAYER_1_CONTROLS: PlayerControls =
    PlayerControls::new(KEY_W, KEY_S, KEY_A, KEY_D, KEY_J);

/// Default Player 2 bindings: arrow keys move, `/` fires.
pub const PLAYER_2_CONTROLS: PlayerControls =
    PlayerControls::new(KEY_UP, KEY_DOWN, KEY_LEFT, KEY_RIGHT, KEY_SLASH);

/// One of the five rebindable actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    /// Move up.
    Up,
    /// Move down.
    Down,
    /// Move left.
    Left,
    /// Move right.
    Right,
    /// Fire.
    Fire,
}

impl Action {
    /// Every action in canonical order.
    pub const ALL: [Self; 5] = [Self::Up, Self::Down, Self::Left, Self::Right, Self::Fire];

    /// Name used in the UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
            Self::Fire => "fire",
        }
    }

    /// Position in the canonical order.
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|action| *action == self)
            .unwrap_or(0)
    }
}

/// Player bindings, persisted across sessions as RON.
///
/// Duplicate codes are allowed: one physical key may drive several actions or
/// both players. The options screen only warns about them.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bindings {
    /// Controls of both players.
    pub players: [PlayerControls; 2],
}

impl Default for Bindings {
    fn default() -> Self {
        Self {
            players: [PLAYER_1_CONTROLS, PLAYER_2_CONTROLS],
        }
    }
}

impl Bindings {
    /// Code bound to one action of one player.
    pub fn code(&self, player: usize, action: Action) -> Option<LogicalKey> {
        let control = self.players.get(player)?;
        Some(match action {
            Action::Up => control.up,
            Action::Down => control.down,
            Action::Left => control.left,
            Action::Right => control.right,
            Action::Fire => control.fire,
        })
    }

    /// Rebinds one action; returns false for an unknown player.
    pub fn set(&mut self, player: usize, action: Action, code: LogicalKey) -> bool {
        let Some(control) = self.players.get_mut(player) else {
            return false;
        };
        match action {
            Action::Up => control.up = code,
            Action::Down => control.down = code,
            Action::Left => control.left = code,
            Action::Right => control.right = code,
            Action::Fire => control.fire = code,
        }
        true
    }

    /// Resets both players to the default keymaps.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Codes bound to more than one action or player, in ordered form.
    pub fn duplicate_codes(&self) -> Vec<LogicalKey> {
        let mut seen = BTreeSet::new();
        let mut duplicates = BTreeSet::new();
        for control in &self.players {
            for code in control.all_codes() {
                if !seen.insert(code) {
                    duplicates.insert(code);
                }
            }
        }
        duplicates.into_iter().collect()
    }

    /// Serializes the bindings to RON.
    pub fn to_ron(&self) -> Result<String, ron::Error> {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
    }

    /// Parses bindings from RON.
    pub fn from_ron(text: &str) -> Result<Self, ron::error::SpannedError> {
        ron::from_str(text)
    }

    /// Loads bindings from a RON file, falling back to the defaults when the
    /// file is absent or invalid.
    pub fn load_or_default(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_ron(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    /// Saves the bindings as RON.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = self.to_ron().map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }
}

/// Pause flag of the battle.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
pub struct Paused(pub bool);

/// Whether the loop is running rather than paused.
fn running(paused: Res<Paused>) -> bool {
    !paused.0
}

/// Toggles pause on Escape, plays the pause sound and releases every held key
/// on resume so keys pressed in the pause menu do not act on the tank.
fn toggle_pause(
    mut keys: MessageReader<KeyboardInput>,
    mut paused: ResMut<Paused>,
    mut input: ResMut<PlayerInput>,
    mut audio: Option<ResMut<AudioManager>>,
) {
    for key in keys.read() {
        if key.key_code != PhysicalKey::Escape || key.state != ButtonState::Pressed || key.repeat {
            continue;
        }
        paused.0 = !paused.0;
        if let Some(audio) = audio.as_mut() {
            audio.request(SoundName::Pause);
        }
        if !paused.0 {
            input.release_all();
        }
        bevy::log::debug!(paused = paused.0, "pause toggled");
    }
}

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
            .init_resource::<Paused>()
            .add_systems(
                PreUpdate,
                (read_keyboard, clear_on_focus_loss, toggle_pause).chain(),
            )
            .add_systems(FixedUpdate, end_input_tick.run_if(running));
    }
}

#[cfg(test)]
#[path = "../tests/unit/input.rs"]
mod tests;
