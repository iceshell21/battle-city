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

/// One guest input sample for a logical frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InputSample {
    /// Effective direction: the most recently pressed held direction key.
    pub direction: Option<Direction>,
    /// Whether fire is held.
    pub fire_held: bool,
    /// Whether fire was newly pressed this frame; a press and release counts,
    /// so fast taps are not lost.
    pub fire_pressed: bool,
}

/// Direction order of the wire encoding.
const SAMPLE_DIRECTIONS: [Direction; 4] = [
    Direction::Up,
    Direction::Down,
    Direction::Left,
    Direction::Right,
];

impl InputSample {
    /// Reads the local key state of one player; the caller runs
    /// [`InputState::end_tick`] afterwards.
    pub fn sample(input: &InputManager, controls: &PlayerControls) -> Self {
        let code = input.last_pressed(&controls.direction_codes());
        Self {
            direction: code.and_then(|code| controls.code_to_direction(code)),
            fire_held: input.is_down(controls.fire),
            fire_pressed: input.fire_pressed(controls),
        }
    }

    /// Encodes the sample into one byte: low 3 bits direction (0 = none),
    /// bit 3 held fire, bit 4 pressed fire.
    pub fn encode(self) -> u8 {
        let direction = match self.direction {
            Some(direction) => {
                SAMPLE_DIRECTIONS
                    .iter()
                    .position(|candidate| *candidate == direction)
                    .unwrap_or(0) as u8
                    + 1
            }
            None => 0,
        };
        direction | if self.fire_held { 8 } else { 0 } | if self.fire_pressed { 16 } else { 0 }
    }

    /// Decodes one byte; direction codes 5 to 7 mean no direction.
    pub fn decode(bits: u8) -> Self {
        let direction = match bits & 7 {
            index @ 1..=4 => Some(SAMPLE_DIRECTIONS[index as usize - 1]),
            _ => None,
        };
        Self {
            direction,
            fire_held: bits & 8 != 0,
            fire_pressed: bits & 16 != 0,
        }
    }
}

/// Virtual up key of the remote player on the host.
pub const REMOTE_UP: KeyCode = KeyCode::new(0x100);
/// Virtual down key of the remote player on the host.
pub const REMOTE_DOWN: KeyCode = KeyCode::new(0x101);
/// Virtual left key of the remote player on the host.
pub const REMOTE_LEFT: KeyCode = KeyCode::new(0x102);
/// Virtual right key of the remote player on the host.
pub const REMOTE_RIGHT: KeyCode = KeyCode::new(0x103);
/// Virtual fire key of the remote player on the host.
pub const REMOTE_FIRE: KeyCode = KeyCode::new(0x104);

/// Controls of the remote player on the host; a real keyboard never produces
/// these codes.
pub const REMOTE_CONTROLS: PlayerControls = PlayerControls::new(
    REMOTE_UP,
    REMOTE_DOWN,
    REMOTE_LEFT,
    REMOTE_RIGHT,
    REMOTE_FIRE,
);

/// Host-side input that replays guest samples as synthetic key events.
#[derive(Debug)]
pub struct RemoteInput {
    manager: InputManager,
    ticks: u32,
}

impl RemoteInput {
    /// Creates the replay input bound to the remote controls.
    pub fn new() -> Self {
        Self {
            manager: InputManager::new(&[REMOTE_CONTROLS]),
            ticks: 0,
        }
    }

    /// Applies one guest sample.
    ///
    /// Every unwanted direction is released unconditionally: a release-all
    /// after a pause suppresses held keys and only a key-up clears that. A
    /// pressed fire is released then pressed so an edge is always produced.
    pub fn apply(&mut self, sample: InputSample) {
        for (code, direction) in [
            (REMOTE_UP, Direction::Up),
            (REMOTE_DOWN, Direction::Down),
            (REMOTE_LEFT, Direction::Left),
            (REMOTE_RIGHT, Direction::Right),
        ] {
            let wanted = sample.direction == Some(direction);
            if wanted && !self.manager.is_down(code) {
                self.manager.key_down(code);
            } else if !wanted {
                self.manager.key_up(code);
            }
        }
        if sample.fire_pressed {
            self.manager.key_up(REMOTE_FIRE);
            self.manager.key_down(REMOTE_FIRE);
        } else if sample.fire_held && !self.manager.is_down(REMOTE_FIRE) {
            self.manager.key_down(REMOTE_FIRE);
        }
        if !sample.fire_held {
            self.manager.key_up(REMOTE_FIRE);
        }
    }

    /// Ends the tick and counts it.
    pub fn end_tick(&mut self) {
        self.manager.end_tick();
        self.ticks += 1;
    }

    /// The replayed key state.
    pub fn manager(&self) -> &InputManager {
        &self.manager
    }

    /// Mutable access to the replayed key state.
    pub fn manager_mut(&mut self) -> &mut InputManager {
        &mut self.manager
    }

    /// Number of finished host ticks.
    pub fn ticks(&self) -> u32 {
        self.ticks
    }
}

impl Default for RemoteInput {
    fn default() -> Self {
        Self::new()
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
