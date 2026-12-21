use super::*;
use bc_core::systems::input::InputState;
use bc_core::types::SoundName;
use bevy::audio::{AudioPlayer, AudioSource};
use bevy::input::keyboard::{Key, NativeKey};
use bevy::time::TimeUpdateStrategy;

use crate::audio::SoundPlugin;

fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(InputPlugin);
    app.update();
    app
}

fn key_event(key: PhysicalKey, state: ButtonState) -> KeyboardInput {
    KeyboardInput {
        key_code: key,
        logical_key: Key::Unidentified(NativeKey::Unidentified),
        state,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    }
}

#[test]
fn test_maps_supported_keys() {
    assert_eq!(logical_key(PhysicalKey::KeyW), Some(KEY_W));
    assert_eq!(logical_key(PhysicalKey::KeyJ), Some(KEY_J));
    assert_eq!(logical_key(PhysicalKey::ArrowUp), Some(KEY_UP));
    assert_eq!(logical_key(PhysicalKey::Slash), Some(KEY_SLASH));
    assert_eq!(logical_key(PhysicalKey::F1), None);
}

#[test]
fn test_default_keymaps_match_original() {
    assert_eq!(PLAYER_1_CONTROLS.up, KEY_W);
    assert_eq!(PLAYER_1_CONTROLS.down, KEY_S);
    assert_eq!(PLAYER_1_CONTROLS.left, KEY_A);
    assert_eq!(PLAYER_1_CONTROLS.right, KEY_D);
    assert_eq!(PLAYER_1_CONTROLS.fire, KEY_J);
    assert_eq!(PLAYER_2_CONTROLS.up, KEY_UP);
    assert_eq!(PLAYER_2_CONTROLS.down, KEY_DOWN);
    assert_eq!(PLAYER_2_CONTROLS.left, KEY_LEFT);
    assert_eq!(PLAYER_2_CONTROLS.right, KEY_RIGHT);
    assert_eq!(PLAYER_2_CONTROLS.fire, KEY_SLASH);
}

#[test]
fn test_reads_press_and_release() {
    let mut app = test_app();
    app.world_mut()
        .write_message(key_event(PhysicalKey::KeyW, ButtonState::Pressed));
    app.update();
    assert!(app
        .world()
        .resource::<PlayerInput>()
        .manager()
        .is_down(KEY_W));
    app.world_mut()
        .write_message(key_event(PhysicalKey::KeyW, ButtonState::Released));
    app.update();
    assert!(!app
        .world()
        .resource::<PlayerInput>()
        .manager()
        .is_down(KEY_W));
}

#[test]
fn test_ignores_unsupported_keys() {
    let mut app = test_app();
    app.world_mut()
        .write_message(key_event(PhysicalKey::F1, ButtonState::Pressed));
    app.update();
    let input = app.world().resource::<PlayerInput>();
    assert_eq!(
        input.manager().last_pressed(&[
            KEY_W, KEY_S, KEY_A, KEY_D, KEY_J, KEY_UP, KEY_DOWN, KEY_LEFT, KEY_RIGHT, KEY_SLASH
        ]),
        None
    );
}

#[test]
fn test_focus_loss_clears_state() {
    let mut app = test_app();
    app.world_mut()
        .write_message(key_event(PhysicalKey::KeyJ, ButtonState::Pressed));
    app.update();
    assert!(app
        .world()
        .resource::<PlayerInput>()
        .manager()
        .is_down(KEY_J));
    app.world_mut().write_message(WindowFocused {
        window: Entity::PLACEHOLDER,
        focused: false,
    });
    app.update();
    assert!(!app
        .world()
        .resource::<PlayerInput>()
        .manager()
        .is_down(KEY_J));
}

#[test]
fn test_end_tick_runs_after_each_fixed_step() {
    let mut app = test_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));
    app.world_mut()
        .write_message(key_event(PhysicalKey::KeyJ, ButtonState::Pressed));
    app.update();
    let input = app.world().resource::<PlayerInput>();
    assert!(!input.manager().fire_pressed(&PLAYER_1_CONTROLS));
    assert!(input.manager().consume_fire(KEY_J));
}

#[test]
fn test_paused_stops_tick_boundary() {
    let mut app = test_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));
    app.world_mut().resource_mut::<Paused>().0 = true;
    app.world_mut()
        .write_message(key_event(PhysicalKey::KeyJ, ButtonState::Pressed));
    app.update();
    assert!(app
        .world()
        .resource::<PlayerInput>()
        .manager()
        .fire_pressed(&PLAYER_1_CONTROLS));
}

#[test]
fn test_key_labels() {
    assert_eq!(key_label(PhysicalKey::KeyW), "w");
    assert_eq!(key_label(PhysicalKey::ArrowUp), "↑");
    assert_eq!(key_label(PhysicalKey::Slash), "/");
    assert_eq!(key_label(PhysicalKey::Escape), "esc");
    assert_eq!(key_label(PhysicalKey::F1), "f1");
    assert_eq!(physical_key(KEY_W), Some(PhysicalKey::KeyW));
    assert_eq!(physical_key(LogicalKey::new(999)), None);
}

#[test]
fn test_bindings_round_trip_ron() {
    let bindings = Bindings::default();
    let text = bindings.to_ron().expect("serialize");
    assert_eq!(Bindings::from_ron(&text).expect("deserialize"), bindings);
}

#[test]
fn test_bindings_set_and_reset() {
    let mut bindings = Bindings::default();
    assert!(bindings.set(0, Action::Fire, LogicalKey::new(42)));
    assert_eq!(bindings.code(0, Action::Fire), Some(LogicalKey::new(42)));
    assert!(!bindings.set(2, Action::Fire, LogicalKey::new(42)));
    assert_eq!(bindings.code(2, Action::Fire), None);
    bindings.reset();
    assert_eq!(bindings, Bindings::default());
}

#[test]
fn test_bindings_report_duplicates() {
    let mut bindings = Bindings::default();
    assert!(bindings.duplicate_codes().is_empty());
    bindings.set(0, Action::Fire, KEY_W);
    assert_eq!(bindings.duplicate_codes(), vec![KEY_W]);
    bindings.set(1, Action::Up, KEY_W);
    assert_eq!(bindings.duplicate_codes(), vec![KEY_W]);
}

#[test]
fn test_bindings_load_missing_file_as_default() {
    let path = std::env::temp_dir().join("bc-bindings-missing-test.ron");
    let _ = std::fs::remove_file(&path);
    assert_eq!(Bindings::load_or_default(&path), Bindings::default());
}

#[test]
fn test_bindings_save_and_load() {
    let path = std::env::temp_dir().join("bc-bindings-roundtrip-test.ron");
    let mut bindings = Bindings::default();
    bindings.set(1, Action::Left, LogicalKey::new(77));
    bindings.save(&path).expect("save");
    assert_eq!(Bindings::load_or_default(&path), bindings);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn test_escape_toggles_pause() {
    let mut app = test_app();
    app.world_mut()
        .write_message(key_event(PhysicalKey::Escape, ButtonState::Pressed));
    app.update();
    assert!(app.world().resource::<Paused>().0);
    app.world_mut()
        .write_message(key_event(PhysicalKey::Escape, ButtonState::Pressed));
    app.update();
    assert!(!app.world().resource::<Paused>().0);
}

#[test]
fn test_resume_releases_held_keys() {
    let mut app = test_app();
    app.world_mut()
        .write_message(key_event(PhysicalKey::KeyW, ButtonState::Pressed));
    app.update();
    assert!(app
        .world()
        .resource::<PlayerInput>()
        .manager()
        .is_down(KEY_W));
    app.world_mut()
        .write_message(key_event(PhysicalKey::Escape, ButtonState::Pressed));
    app.update();
    assert!(app.world().resource::<Paused>().0);
    app.world_mut()
        .write_message(key_event(PhysicalKey::Escape, ButtonState::Pressed));
    app.update();
    assert!(!app.world().resource::<Paused>().0);
    let input = app.world().resource::<PlayerInput>();
    assert!(!input.manager().is_down(KEY_W));
    assert!(input.manager().held(&PLAYER_1_CONTROLS));
}

#[test]
fn test_pause_plays_sound() {
    let mut app = test_app();
    app.add_plugins(SoundPlugin);
    app.world_mut()
        .resource_mut::<AudioManager>()
        .register(SoundName::Pause, Handle::default());
    app.world_mut()
        .write_message(key_event(PhysicalKey::Escape, ButtonState::Pressed));
    app.update();
    let world = app.world_mut();
    let mut query = world.query::<&AudioPlayer<AudioSource>>();
    let voices: Vec<Handle<AudioSource>> =
        query.iter(world).map(|player| player.0.clone()).collect();
    assert_eq!(voices, vec![Handle::default()]);
}

#[test]
fn test_release_all_keeps_held() {
    let mut app = test_app();
    app.world_mut()
        .write_message(key_event(PhysicalKey::KeyW, ButtonState::Pressed));
    app.update();
    app.world_mut().resource_mut::<PlayerInput>().release_all();
    let input = app.world().resource::<PlayerInput>();
    assert!(!input.manager().is_down(KEY_W));
    assert!(input.manager().held(&PLAYER_1_CONTROLS));
}
