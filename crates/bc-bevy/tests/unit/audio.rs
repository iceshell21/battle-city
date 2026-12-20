use super::*;
use bevy::audio::PlaybackMode;
use std::collections::BTreeSet;

fn manager_with_sounds() -> AudioManager {
    let mut manager = AudioManager::default();
    for name in SOUND_NAMES {
        manager.register(name, Handle::default());
    }
    manager
}

#[test]
fn test_sound_bytes_cover_every_name() {
    let mut seen = BTreeSet::new();
    for (name, bytes) in SOUND_BYTES {
        assert!(seen.insert(name), "{name:?} is duplicated");
        assert!(bytes.starts_with(b"OggS"), "{name:?} is not an OGG file");
    }
    assert_eq!(seen.len(), 12);
    assert!(!sound_bytes(SoundName::Pause).is_empty());
}

#[test]
fn test_load_registers_embedded_sounds() {
    let mut manager = AudioManager::default();
    let mut assets = Assets::<AudioSource>::default();
    manager.load(&mut assets);
    assert_eq!(assets.len(), 12);
    for name in SOUND_NAMES {
        let handle = manager.handle(name).expect("handle");
        let source = assets.get(&handle).expect("source");
        assert!(!source.bytes.is_empty());
    }
}

#[test]
fn test_missing_sound_is_silent() {
    let mut manager = AudioManager::default();
    manager.request(SoundName::Pause);
    assert!(manager.drain().is_empty());
}

#[test]
fn test_muted_gates_new_playback() {
    let mut manager = manager_with_sounds();
    manager.set_muted(true);
    assert!(manager.is_muted());
    manager.request(SoundName::Pause);
    assert!(manager.drain().is_empty());

    manager.set_muted(false);
    manager.request(SoundName::Pause);
    assert_eq!(manager.drain(), vec![SoundName::Pause]);
}

#[test]
fn test_same_sound_overlaps() {
    let mut manager = manager_with_sounds();
    manager.request(SoundName::BulletHit1);
    manager.request(SoundName::BulletHit1);
    assert_eq!(manager.drain(), vec![SoundName::BulletHit1; 2]);
    assert!(manager.drain().is_empty());
}

#[test]
fn test_audio_port_forwards_requests() {
    let mut manager = manager_with_sounds();
    AudioPort::play(&mut manager, SoundName::StageStart);
    assert_eq!(manager.drain(), vec![SoundName::StageStart]);
}

#[test]
fn test_flushes_one_voice_per_request() {
    let mut app = App::new();
    app.init_resource::<AudioManager>();
    app.add_systems(Update, flush_audio);
    {
        let mut manager = app.world_mut().resource_mut::<AudioManager>();
        manager.register(SoundName::Pause, Handle::default());
        manager.request(SoundName::Pause);
        manager.request(SoundName::Pause);
    }
    app.update();
    let world = app.world_mut();
    let mut query = world.query::<(&AudioPlayer<AudioSource>, &PlaybackSettings)>();
    let voices: Vec<bool> = query
        .iter(world)
        .map(|(_, settings)| matches!(settings.mode, PlaybackMode::Despawn))
        .collect();
    assert_eq!(voices.len(), 2);
    assert!(voices.iter().all(|despawn| *despawn));
}

#[test]
fn test_plugin_registers_manager() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(SoundPlugin);
    app.update();
    assert!(app.world().get_resource::<AudioManager>().is_some());
}
