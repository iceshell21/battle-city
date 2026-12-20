//! Audio adapter: one shared manager that turns sound requests into
//! one-shot Bevy audio voices.
//!
//! The engine only knows the [`AudioPort`] boundary. Requests are queued on
//! the manager and spawned as independent voices, so the same sound may
//! overlap with itself without limit. A missing sound, muted audio or no
//! audio device all degrade to silence instead of failing.

use std::collections::BTreeMap;

use bc_core::types::{AudioPort, SoundName};
use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings};
use bevy::prelude::*;

/// Every sound of the closed set, in declaration order.
pub const SOUND_NAMES: [SoundName; 12] = [
    SoundName::StageStart,
    SoundName::GameOver,
    SoundName::BulletShot,
    SoundName::BulletHit1,
    SoundName::BulletHit2,
    SoundName::Explosion1,
    SoundName::Explosion2,
    SoundName::Pause,
    SoundName::PowerupAppear,
    SoundName::PowerupPick,
    SoundName::Statistics1,
    SoundName::SnowSlide,
];

/// File stem of a sound, equal to its asset file name.
pub fn sound_file(name: SoundName) -> &'static str {
    match name {
        SoundName::StageStart => "stage_start",
        SoundName::GameOver => "game_over",
        SoundName::BulletShot => "bullet_shot",
        SoundName::BulletHit1 => "bullet_hit_1",
        SoundName::BulletHit2 => "bullet_hit_2",
        SoundName::Explosion1 => "explosion_1",
        SoundName::Explosion2 => "explosion_2",
        SoundName::Pause => "pause",
        SoundName::PowerupAppear => "powerup_appear",
        SoundName::PowerupPick => "powerup_pick",
        SoundName::Statistics1 => "statistics_1",
        SoundName::SnowSlide => "snow_slide",
    }
}

/// Asset path of a sound.
pub fn sound_path(name: SoundName) -> String {
    format!("sounds/{}.ogg", sound_file(name))
}

/// One shared audio manager implementing the engine's audio port.
#[derive(Resource, Debug, Default)]
pub struct AudioManager {
    sounds: BTreeMap<SoundName, Handle<AudioSource>>,
    pending: Vec<SoundName>,
    muted: bool,
}

impl AudioManager {
    /// Registers a loaded sound handle.
    pub fn register(&mut self, name: SoundName, handle: Handle<AudioSource>) {
        self.sounds.insert(name, handle);
    }

    /// Loads every sound from the asset server.
    ///
    /// Loading happens once per application lifetime; failures are not
    /// retried and leave the sound silent.
    pub fn load(&mut self, assets: &AssetServer) {
        for name in SOUND_NAMES {
            self.register(name, assets.load(sound_path(name)));
        }
        bevy::log::debug!(sounds = self.sounds.len(), "sounds requested");
    }

    /// Handle of a sound, if it was loaded.
    pub fn handle(&self, name: SoundName) -> Option<Handle<AudioSource>> {
        self.sounds.get(&name).cloned()
    }

    /// Whether a sound handle exists.
    pub fn has(&self, name: SoundName) -> bool {
        self.sounds.contains_key(&name)
    }

    /// Mutes future playback; already playing voices continue.
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    /// Whether new playback is muted.
    pub fn is_muted(&self) -> bool {
        self.muted
    }

    /// Requests a sound.
    ///
    /// Ignored when muted or when the sound is unavailable: there is no
    /// substitute, no retry and no error.
    pub fn request(&mut self, name: SoundName) {
        if self.muted {
            return;
        }
        if !self.has(name) {
            bevy::log::debug!(?name, "sound unavailable, staying silent");
            return;
        }
        self.pending.push(name);
    }

    /// Takes the queued requests.
    pub fn drain(&mut self) -> Vec<SoundName> {
        std::mem::take(&mut self.pending)
    }
}

impl AudioPort for AudioManager {
    fn play(&mut self, name: SoundName) {
        self.request(name);
    }
}

/// Loads the sounds once at startup.
fn load_sounds(mut manager: ResMut<AudioManager>, assets: Res<AssetServer>) {
    manager.load(&assets);
}

/// Turns queued requests into one-shot voices.
fn flush_audio(mut commands: Commands, mut manager: ResMut<AudioManager>) {
    for name in manager.drain() {
        let Some(handle) = manager.handle(name) else {
            continue;
        };
        commands.spawn((AudioPlayer(handle), PlaybackSettings::DESPAWN));
    }
}

/// Audio adapter plugin.
#[derive(Debug, Clone, Copy, Default)]
pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AudioManager>()
            .add_systems(Update, flush_audio);
        if app.world().get_resource::<AssetServer>().is_some() {
            app.add_systems(Startup, load_sounds);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/audio.rs"]
mod tests;
