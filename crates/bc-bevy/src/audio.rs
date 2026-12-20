//! Audio adapter: one shared manager that turns sound requests into
//! one-shot Bevy audio voices.
//!
//! The engine only knows the [`AudioPort`] boundary. Requests are queued on
//! the manager and spawned as independent voices, so the same sound may
//! overlap with itself without limit. A missing sound, muted audio or no
//! audio device all degrade to silence instead of failing.

use std::collections::BTreeMap;
use std::sync::Arc;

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

/// Sound data of every name, compiled into the binary.
///
/// The OGG files live under `assets/sounds/` as the sources of these byte
/// slices; the running application never reads them from disk.
const SOUND_BYTES: [(SoundName, &[u8]); 12] = [
    (
        SoundName::StageStart,
        include_bytes!("../../../assets/sounds/stage_start.ogg"),
    ),
    (
        SoundName::GameOver,
        include_bytes!("../../../assets/sounds/game_over.ogg"),
    ),
    (
        SoundName::BulletShot,
        include_bytes!("../../../assets/sounds/bullet_shot.ogg"),
    ),
    (
        SoundName::BulletHit1,
        include_bytes!("../../../assets/sounds/bullet_hit_1.ogg"),
    ),
    (
        SoundName::BulletHit2,
        include_bytes!("../../../assets/sounds/bullet_hit_2.ogg"),
    ),
    (
        SoundName::Explosion1,
        include_bytes!("../../../assets/sounds/explosion_1.ogg"),
    ),
    (
        SoundName::Explosion2,
        include_bytes!("../../../assets/sounds/explosion_2.ogg"),
    ),
    (
        SoundName::Pause,
        include_bytes!("../../../assets/sounds/pause.ogg"),
    ),
    (
        SoundName::PowerupAppear,
        include_bytes!("../../../assets/sounds/powerup_appear.ogg"),
    ),
    (
        SoundName::PowerupPick,
        include_bytes!("../../../assets/sounds/powerup_pick.ogg"),
    ),
    (
        SoundName::Statistics1,
        include_bytes!("../../../assets/sounds/statistics_1.ogg"),
    ),
    (
        SoundName::SnowSlide,
        include_bytes!("../../../assets/sounds/snow_slide.ogg"),
    ),
];

/// Embedded OGG data of a sound.
pub fn sound_bytes(name: SoundName) -> &'static [u8] {
    SOUND_BYTES
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, bytes)| *bytes)
        .unwrap_or(&[])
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

    /// Loads every embedded sound into the audio assets.
    ///
    /// Loading happens once per application lifetime; a name that is missing
    /// stays silent.
    pub fn load(&mut self, assets: &mut Assets<AudioSource>) {
        for (name, bytes) in SOUND_BYTES {
            let source = AudioSource {
                bytes: Arc::from(bytes),
            };
            self.register(name, assets.add(source));
        }
        bevy::log::debug!(sounds = self.sounds.len(), "sounds embedded");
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

/// Loads the embedded sounds once at startup.
fn load_sounds(mut manager: ResMut<AudioManager>, mut assets: ResMut<Assets<AudioSource>>) {
    manager.load(&mut assets);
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
        if app.world().get_resource::<Assets<AudioSource>>().is_some() {
            app.add_systems(Startup, load_sounds);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/audio.rs"]
mod tests;
