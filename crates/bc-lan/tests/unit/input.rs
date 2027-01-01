use super::*;
use bc_core::systems::input::InputManager;

fn controls() -> PlayerControls {
    PlayerControls::new(
        KeyCode::new(1),
        KeyCode::new(2),
        KeyCode::new(3),
        KeyCode::new(4),
        KeyCode::new(5),
    )
}

#[test]
fn test_encode_decode() {
    for (direction, bits) in [
        (None, 0),
        (Some(Direction::Up), 1),
        (Some(Direction::Down), 2),
        (Some(Direction::Left), 3),
        (Some(Direction::Right), 4),
    ] {
        let sample = InputSample {
            direction,
            fire_held: false,
            fire_pressed: false,
        };
        assert_eq!(encode_input(&sample), bits);
        assert_eq!(decode_input(bits), sample);
    }
    let sample = InputSample {
        direction: Some(Direction::Up),
        fire_held: true,
        fire_pressed: true,
    };
    assert_eq!(encode_input(&sample), 1 | 8 | 16);
    assert_eq!(decode_input(1 | 8 | 16), sample);
    for invalid in [5, 6, 7] {
        assert_eq!(decode_input(invalid).direction, None);
    }
    assert_eq!(decode_input(4 | 32), decode_input(4), "higher bits ignored");
}

#[test]
fn test_round_trips_every_input_sample() {
    for direction in [
        None,
        Some(Direction::Up),
        Some(Direction::Down),
        Some(Direction::Left),
        Some(Direction::Right),
    ] {
        for fire_held in [false, true] {
            for fire_pressed in [false, true] {
                let sample = InputSample {
                    direction,
                    fire_held,
                    fire_pressed,
                };
                let bits = encode_input(&sample);
                assert!(bits < 32);
                assert_eq!(decode_input(bits), sample);
            }
        }
    }
}

#[test]
fn test_sample_input() {
    let control = controls();
    let mut manager = InputManager::new(&[control]);
    assert_eq!(sample_input(&manager, &control), InputSample::default());
    manager.key_down(control.up);
    manager.key_down(control.left);
    assert_eq!(
        sample_input(&manager, &control).direction,
        Some(Direction::Left),
        "the most recent press wins"
    );
    manager.key_up(control.left);
    assert_eq!(
        sample_input(&manager, &control).direction,
        Some(Direction::Up)
    );
    manager.key_down(control.fire);
    let sample = sample_input(&manager, &control);
    assert!(sample.fire_held);
    assert!(sample.fire_pressed);
    manager.end_tick();
    assert!(!sample_input(&manager, &control).fire_pressed);
    assert!(sample_input(&manager, &control).fire_held);
}

#[test]
fn test_apply_remote() {
    let mut host = HostInput::new(&[controls(), REMOTE_CONTROL]);
    host.apply_remote(&InputSample {
        direction: Some(Direction::Up),
        fire_held: true,
        fire_pressed: true,
    });
    assert!(host.manager().is_down(REMOTE_UP));
    assert!(host.manager().is_down(REMOTE_FIRE));
    assert!(host.manager().fire_pressed(&REMOTE_CONTROL));
    host.apply_remote(&InputSample {
        direction: Some(Direction::Down),
        fire_held: true,
        fire_pressed: false,
    });
    assert!(!host.manager().is_down(REMOTE_UP));
    assert!(host.manager().is_down(REMOTE_DOWN));
    assert!(!host.manager().is_down(REMOTE_LEFT));
}

#[test]
fn test_maps_remote_sample_to_virtual_keys() {
    let mut input = HostInput::new(&[REMOTE_CONTROL]);
    input.apply_remote(&InputSample {
        direction: Some(Direction::Up),
        fire_held: false,
        fire_pressed: false,
    });
    assert_eq!(
        input
            .manager()
            .last_pressed(&REMOTE_CONTROL.direction_codes()),
        Some(REMOTE_UP)
    );
    input.apply_remote(&InputSample {
        direction: Some(Direction::Left),
        fire_held: false,
        fire_pressed: false,
    });
    assert_eq!(
        input
            .manager()
            .last_pressed(&REMOTE_CONTROL.direction_codes()),
        Some(REMOTE_LEFT)
    );
    assert!(!input.manager().is_down(REMOTE_UP));

    input.apply_remote(&InputSample {
        direction: None,
        fire_held: false,
        fire_pressed: true,
    });
    assert_eq!(
        input
            .manager()
            .last_pressed(&REMOTE_CONTROL.direction_codes()),
        None
    );
    assert!(input.manager().consume_fire(REMOTE_FIRE));
    assert!(input.manager().fire_pressed(&REMOTE_CONTROL));
    input.end_tick();
    assert!(!input.manager().consume_fire(REMOTE_FIRE));
    assert_eq!(input.ticks(), 1);

    input.apply_remote(&InputSample {
        direction: None,
        fire_held: true,
        fire_pressed: true,
    });
    input.end_tick();
    input.apply_remote(&InputSample {
        direction: None,
        fire_held: true,
        fire_pressed: false,
    });
    assert!(!input.manager().fire_pressed(&REMOTE_CONTROL));
    assert!(input.manager().consume_fire(REMOTE_FIRE));
    input.apply_remote(&InputSample {
        direction: None,
        fire_held: false,
        fire_pressed: false,
    });
    assert!(!input.manager().consume_fire(REMOTE_FIRE));
}

#[test]
fn test_release_all_suspends_remote_keys() {
    let mut input = HostInput::new(&[REMOTE_CONTROL]);
    input.apply_remote(&InputSample {
        direction: Some(Direction::Up),
        fire_held: true,
        fire_pressed: true,
    });
    input.manager_mut().release_all();
    input.apply_remote(&InputSample {
        direction: Some(Direction::Up),
        fire_held: true,
        fire_pressed: false,
    });
    assert!(!input.manager().is_down(REMOTE_UP));
    assert!(!input.manager().consume_fire(REMOTE_FIRE));
    input.apply_remote(&InputSample {
        direction: None,
        fire_held: false,
        fire_pressed: false,
    });
    input.apply_remote(&InputSample {
        direction: Some(Direction::Up),
        fire_held: true,
        fire_pressed: false,
    });
    assert!(input.manager().is_down(REMOTE_UP));
    assert!(input.manager().consume_fire(REMOTE_FIRE));
}

#[test]
fn test_apply_remote_releases() {
    let mut host = HostInput::new(&[REMOTE_CONTROL]);
    host.apply_remote(&InputSample {
        direction: Some(Direction::Left),
        fire_held: true,
        fire_pressed: false,
    });
    host.manager_mut().release_all();
    assert!(!host.manager().is_down(REMOTE_LEFT));
    host.apply_remote(&InputSample {
        direction: None,
        fire_held: false,
        fire_pressed: false,
    });
    assert!(!host.manager().is_down(REMOTE_FIRE));
    host.apply_remote(&InputSample {
        direction: Some(Direction::Left),
        fire_held: true,
        fire_pressed: true,
    });
    assert!(host.manager().fire_pressed(&REMOTE_CONTROL));
}

#[test]
fn test_host_ticks() {
    let mut host = HostInput::new(&[REMOTE_CONTROL]);
    assert_eq!(host.ticks(), 0);
    host.end_tick();
    host.end_tick();
    assert_eq!(host.ticks(), 2);
}
