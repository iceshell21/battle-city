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
