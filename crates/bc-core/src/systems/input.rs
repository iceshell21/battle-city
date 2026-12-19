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
mod tests {
    use super::*;

    const UP: KeyCode = KeyCode::new(1);
    const DOWN: KeyCode = KeyCode::new(2);
    const LEFT: KeyCode = KeyCode::new(3);
    const RIGHT: KeyCode = KeyCode::new(4);
    const FIRE: KeyCode = KeyCode::new(5);

    fn controls() -> PlayerControls {
        PlayerControls::new(UP, DOWN, LEFT, RIGHT, FIRE)
    }

    #[derive(Default)]
    struct MockInput {
        order: Vec<KeyCode>,
        down: Vec<KeyCode>,
        fire_edge: Vec<KeyCode>,
        touched: Vec<KeyCode>,
        held: Vec<KeyCode>,
    }

    impl InputState for MockInput {
        fn last_pressed(&self, codes: &[KeyCode]) -> Option<KeyCode> {
            self.order
                .iter()
                .rev()
                .copied()
                .find(|code| codes.contains(code))
        }

        fn consume_fire(&self, code: KeyCode) -> bool {
            self.down.contains(&code) || self.fire_edge.contains(&code)
        }

        fn fire_pressed(&self, controls: &PlayerControls) -> bool {
            self.fire_edge.contains(&controls.fire)
        }

        fn touched(&self, controls: &PlayerControls) -> bool {
            controls
                .all_codes()
                .iter()
                .any(|code| self.touched.contains(code))
        }

        fn held(&self, controls: &PlayerControls) -> bool {
            controls
                .all_codes()
                .iter()
                .any(|code| self.held.contains(code))
        }

        fn end_tick(&mut self) {
            self.fire_edge.clear();
        }
    }

    fn tank(direction: Direction) -> Tank {
        let mut tank = Tank::new(1, crate::types::TankSide::Player, 64.0, 64.0);
        tank.direction = direction;
        tank
    }

    #[test]
    fn test_most_recent_key_wins() {
        let input = MockInput {
            order: vec![UP, LEFT],
            ..MockInput::default()
        };
        assert_eq!(
            player_intent(&input, &controls(), &tank(Direction::Up)),
            Some(Input::Turn {
                direction: Direction::Left
            })
        );
    }

    #[test]
    fn test_no_key_means_stop() {
        let input = MockInput::default();
        assert_eq!(
            player_intent(&input, &controls(), &tank(Direction::Up)),
            None
        );
    }

    #[test]
    fn test_turns_to_new_direction() {
        let input = MockInput {
            order: vec![DOWN],
            ..MockInput::default()
        };
        assert_eq!(
            player_intent(&input, &controls(), &tank(Direction::Up)),
            Some(Input::Turn {
                direction: Direction::Down
            })
        );
    }

    #[test]
    fn test_moves_forward_in_current_direction() {
        let input = MockInput {
            order: vec![RIGHT],
            ..MockInput::default()
        };
        assert_eq!(
            player_intent(&input, &controls(), &tank(Direction::Right)),
            Some(Input::Forward { max_distance: None })
        );
    }

    #[test]
    fn test_held_fire_repeats() {
        let input = MockInput {
            down: vec![FIRE],
            ..MockInput::default()
        };
        let controls = controls();
        let controller = KeyboardController::new(&input, &controls);
        assert!(controller.fire());
        assert!(controller.fire());
    }

    #[test]
    fn test_edge_is_cleared_by_end_tick() {
        let mut input = MockInput {
            fire_edge: vec![FIRE],
            ..MockInput::default()
        };
        let controls = controls();
        {
            let controller = KeyboardController::new(&input, &controls);
            assert!(controller.fire());
        }
        input.end_tick();
        let controller = KeyboardController::new(&input, &controls);
        assert!(!controller.fire());
    }

    #[test]
    fn test_touched_and_held_queries() {
        let input = MockInput {
            touched: vec![FIRE],
            held: vec![DOWN],
            ..MockInput::default()
        };
        assert!(input.touched(&controls()));
        assert!(input.held(&controls()));

        let quiet = MockInput::default();
        assert!(!quiet.touched(&controls()));
        assert!(!quiet.held(&controls()));
    }

    #[test]
    fn test_fire_pressed_is_edge_only() {
        let held_only = MockInput {
            down: vec![FIRE],
            ..MockInput::default()
        };
        assert!(!held_only.fire_pressed(&controls()));

        let mut edge = MockInput {
            fire_edge: vec![FIRE],
            ..MockInput::default()
        };
        assert!(edge.fire_pressed(&controls()));
        edge.end_tick();
        assert!(!edge.fire_pressed(&controls()));
    }
}
