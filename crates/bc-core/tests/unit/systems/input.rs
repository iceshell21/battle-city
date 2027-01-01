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

const OTHER: KeyCode = KeyCode::new(9);

fn manager() -> InputManager {
    InputManager::new(&[controls()])
}

#[test]
fn test_codes_keep_canonical_order() {
    let controls = controls();
    assert_eq!(controls.direction_codes(), [UP, DOWN, LEFT, RIGHT]);
    assert_eq!(controls.all_codes(), [UP, DOWN, LEFT, RIGHT, FIRE]);
}

#[test]
fn test_duplicate_direction_resolves_in_canonical_order() {
    let shared = KeyCode::new(7);
    let controls = PlayerControls::new(UP, DOWN, shared, shared, FIRE);
    assert_eq!(controls.code_to_direction(shared), Some(Direction::Left));
    assert_eq!(controls.code_to_direction(FIRE), None);
    assert_eq!(controls.code_to_direction(OTHER), None);
}

#[test]
fn test_press_records_down_order_and_edge() {
    let mut input = manager();
    input.key_down(UP);
    assert!(input.is_down(UP));
    assert_eq!(input.last_pressed(&[UP, DOWN]), Some(UP));

    input.key_down(FIRE);
    assert!(input.consume_fire(FIRE));
    input.end_tick();
    assert!(input.consume_fire(FIRE));
    input.key_up(FIRE);
    assert!(!input.consume_fire(FIRE));
}

#[test]
fn test_auto_repeat_is_idempotent() {
    let mut input = manager();
    input.key_down(FIRE);
    input.end_tick();
    input.key_down(FIRE);
    input.key_up(FIRE);
    assert!(!input.consume_fire(FIRE));
    assert_eq!(input.last_pressed(&[FIRE]), None);
}

#[test]
fn test_release_removes_key_but_keeps_edge() {
    let mut input = manager();
    input.key_down(UP);
    input.key_up(UP);
    assert!(!input.is_down(UP));
    assert_eq!(input.last_pressed(&[UP]), None);
    assert!(input.consume_fire(UP));
}

#[test]
fn test_most_recent_press_wins() {
    let mut input = manager();
    input.key_down(UP);
    input.key_down(LEFT);
    assert_eq!(input.last_pressed(&[UP, LEFT]), Some(LEFT));
    input.key_up(LEFT);
    assert_eq!(input.last_pressed(&[UP, LEFT]), Some(UP));
    input.key_down(LEFT);
    assert_eq!(input.last_pressed(&[UP, LEFT]), Some(LEFT));
}

#[test]
fn test_consume_fire_is_held_or_edge_and_non_destructive() {
    let mut input = manager();
    input.key_down(FIRE);
    assert!(input.consume_fire(FIRE));
    assert!(input.consume_fire(FIRE));
    input.key_up(FIRE);
    assert!(input.consume_fire(FIRE));
    input.end_tick();
    assert!(!input.consume_fire(FIRE));

    input.key_down(FIRE);
    input.end_tick();
    assert!(input.consume_fire(FIRE));
}

#[test]
fn test_touched_tracks_activity_and_clears_at_tick() {
    let mut input = manager();
    let controls = controls();
    input.key_down(UP);
    assert!(input.touched(&controls));
    input.end_tick();
    assert!(!input.touched(&controls));

    input.key_down(UP);
    assert!(input.touched(&controls));

    input.end_tick();
    input.key_down(OTHER);
    assert!(!input.touched(&controls));

    input.end_tick();
    input.key_up(UP);
    assert!(!input.touched(&controls));
}

#[test]
fn test_held_survives_release_all() {
    let mut input = manager();
    let controls = controls();
    input.key_down(UP);
    input.release_all();
    assert!(!input.is_down(UP));
    assert!(input.held(&controls));
    assert!(!input.touched(&controls));
    assert_eq!(input.last_pressed(&[UP]), None);

    input.key_down(UP);
    assert!(!input.is_down(UP));
    input.key_up(UP);
    input.key_down(UP);
    assert!(input.is_down(UP));
}

#[test]
fn test_release_all_suspends_fire_until_released() {
    let mut input = manager();
    input.key_down(FIRE);
    input.release_all();
    assert!(!input.consume_fire(FIRE));
    input.key_down(FIRE);
    assert!(!input.consume_fire(FIRE));
    input.key_up(FIRE);
    input.key_down(FIRE);
    assert!(input.consume_fire(FIRE));
}

#[test]
fn test_clear_discards_suppression() {
    let mut input = manager();
    input.key_down(UP);
    input.release_all();
    input.clear();
    assert!(!input.held(&controls()));
    input.key_down(UP);
    assert!(input.is_down(UP));
}

#[test]
fn test_end_tick_keeps_down_and_order() {
    let mut input = manager();
    input.key_down(UP);
    input.end_tick();
    assert!(input.is_down(UP));
    assert_eq!(input.last_pressed(&[UP]), Some(UP));
}

#[test]
fn test_empty_controls_handle_nothing() {
    let empty = InputManager::new(&[]);
    assert!(!empty.is_handled(UP));
    let bound = manager();
    assert!(bound.is_handled(FIRE));
    assert!(!bound.is_handled(OTHER));
}

#[test]
fn test_encodes_and_decodes_samples() {
    assert_eq!(InputSample::default().encode(), 0);
    assert_eq!(InputSample::decode(0), InputSample::default());
    for (direction, bits) in [
        (Direction::Up, 1u8),
        (Direction::Down, 2),
        (Direction::Left, 3),
        (Direction::Right, 4),
    ] {
        let full = InputSample {
            direction: Some(direction),
            fire_held: true,
            fire_pressed: true,
        };
        assert_eq!(full.encode(), bits | 8 | 16);
        assert_eq!(InputSample::decode(full.encode()), full);
        let plain = InputSample {
            direction: Some(direction),
            ..InputSample::default()
        };
        assert_eq!(plain.encode(), bits);
    }
    assert_eq!(InputSample::decode(5).direction, None);
    assert_eq!(InputSample::decode(7).direction, None);
}

#[test]
fn test_samples_local_input() {
    let mut input = manager();
    let controls = controls();
    input.key_down(LEFT);
    input.key_down(FIRE);
    let sample = InputSample::sample(&input, &controls);
    assert_eq!(sample.direction, Some(Direction::Left));
    assert!(sample.fire_held);
    assert!(sample.fire_pressed);

    input.end_tick();
    let sample = InputSample::sample(&input, &controls);
    assert!(!sample.fire_pressed);
    assert!(sample.fire_held);

    input.key_up(LEFT);
    input.key_up(FIRE);
    let sample = InputSample::sample(&input, &controls);
    assert_eq!(sample.direction, None);
    assert!(!sample.fire_held);
}

#[test]
fn test_remote_input_replays_direction() {
    let mut remote = RemoteInput::new();
    remote.apply(InputSample {
        direction: Some(Direction::Left),
        ..InputSample::default()
    });
    assert!(remote.manager().is_down(REMOTE_LEFT));
    assert!(!remote.manager().is_down(REMOTE_UP));
    remote.apply(InputSample {
        direction: Some(Direction::Up),
        ..InputSample::default()
    });
    assert!(!remote.manager().is_down(REMOTE_LEFT));
    assert!(remote.manager().is_down(REMOTE_UP));
}

#[test]
fn test_remote_input_forces_fire_edge() {
    let mut remote = RemoteInput::new();
    remote.apply(InputSample {
        fire_held: true,
        ..InputSample::default()
    });
    assert!(remote.manager().consume_fire(REMOTE_FIRE));
    remote.end_tick();
    assert!(!remote.manager().fire_pressed(&REMOTE_CONTROLS));

    remote.apply(InputSample {
        fire_held: true,
        ..InputSample::default()
    });
    assert!(!remote.manager().fire_pressed(&REMOTE_CONTROLS));

    remote.apply(InputSample {
        fire_held: true,
        fire_pressed: true,
        ..InputSample::default()
    });
    assert!(remote.manager().fire_pressed(&REMOTE_CONTROLS));

    remote.end_tick();
    remote.apply(InputSample::default());
    assert!(!remote.manager().consume_fire(REMOTE_FIRE));
}

#[test]
fn test_remote_input_clears_suppression_on_release() {
    let mut remote = RemoteInput::new();
    let up = InputSample {
        direction: Some(Direction::Up),
        ..InputSample::default()
    };
    remote.apply(up);
    remote.manager_mut().release_all();
    assert!(!remote.manager().is_down(REMOTE_UP));
    remote.apply(up);
    assert!(!remote.manager().is_down(REMOTE_UP));
    remote.apply(InputSample::default());
    remote.apply(up);
    assert!(remote.manager().is_down(REMOTE_UP));
}

#[test]
fn test_remote_input_counts_ticks() {
    let mut remote = RemoteInput::new();
    assert_eq!(remote.ticks(), 0);
    remote.end_tick();
    remote.end_tick();
    assert_eq!(remote.ticks(), 2);
}

#[test]
fn test_shared_key_drives_every_binding() {
    let p1 = PlayerControls::new(UP, DOWN, LEFT, RIGHT, FIRE);
    let p2 = PlayerControls::new(UP, DOWN, LEFT, RIGHT, OTHER);
    let mut input = InputManager::new(&[p1, p2]);
    input.key_down(UP);
    assert!(input.touched(&p1));
    assert!(input.touched(&p2));
    input.key_down(OTHER);
    assert!(input.consume_fire(p2.fire));
}

#[test]
fn test_suspends_held_keys_after_release_all() {
    let mut input = manager();
    let controls = controls();
    input.key_down(FIRE);
    input.key_down(UP);
    assert!(input.consume_fire(FIRE));

    input.release_all();
    assert!(!input.consume_fire(FIRE));
    assert_eq!(input.last_pressed(&[UP]), None);

    input.key_down(FIRE);
    assert!(!input.consume_fire(FIRE));
    input.key_down(UP);
    assert_eq!(input.last_pressed(&[UP]), None);

    input.key_up(FIRE);
    input.key_down(FIRE);
    assert!(input.consume_fire(FIRE));
    assert!(input.touched(&controls));
}

#[test]
fn test_tracks_touched_per_player() {
    let p1 = PlayerControls::new(UP, DOWN, LEFT, RIGHT, FIRE);
    let p2 = PlayerControls::new(
        KeyCode::new(11),
        KeyCode::new(12),
        KeyCode::new(13),
        KeyCode::new(14),
        KeyCode::new(15),
    );
    let escape = KeyCode::new(99);
    let mut input = InputManager::new(&[p1, p2]);
    input.key_down(escape);
    input.key_down(p2.up);
    assert!(!input.touched(&p1));
    assert!(input.touched(&p2));

    input.key_down(p1.left);
    input.key_up(p1.left);
    assert!(input.touched(&p1));
    input.end_tick();
    assert!(!input.touched(&p1));
    assert!(!input.touched(&p2));
}

#[test]
fn test_separates_held_from_logical_down() {
    let mut input = manager();
    let controls = controls();
    input.key_down(UP);
    input.release_all();
    assert!(!input.touched(&controls));
    assert!(input.held(&controls));

    input.key_down(UP);
    assert!(input.touched(&controls));
    assert!(!input.is_down(UP));

    input.key_up(UP);
    assert!(!input.held(&controls));
}

#[test]
fn test_counts_shared_key_for_both_players() {
    let p1 = PlayerControls::new(UP, DOWN, LEFT, RIGHT, FIRE);
    let p2 = PlayerControls::new(
        KeyCode::new(11),
        KeyCode::new(12),
        KeyCode::new(13),
        KeyCode::new(14),
        p1.fire,
    );
    let mut input = InputManager::new(&[p1, p2]);
    input.key_down(p1.fire);
    assert!(input.touched(&p1));
    assert!(input.touched(&p2));
}

#[test]
fn test_handles_remapped_bound_keys() {
    let space = KeyCode::new(10);
    let default = InputManager::new(&[controls()]);
    assert!(default.is_handled(FIRE));
    assert!(default.is_handled(UP));
    assert!(!default.is_handled(space));

    let remapped = PlayerControls::new(UP, DOWN, LEFT, RIGHT, space);
    let input = InputManager::new(&[remapped]);
    assert!(input.is_handled(space));
    assert!(input.is_handled(UP));
    assert!(!input.is_handled(FIRE));
    assert!(!input.is_handled(OTHER));
}
