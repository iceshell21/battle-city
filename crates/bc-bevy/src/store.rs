//! Shared UI store: settings, last game, custom stages and the animation
//! clock.
//!
//! The store is one Bevy resource with the same fields and transitions as the
//! original UI store. Only the settings survive a session: they are saved as a
//! versioned RON envelope, while the last game and the editor content behave
//! like power-cycling the machine (they are gone after a restart).

use std::path::Path;

use bc_core::types::RawStageConfig;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::input::{Action, Bindings};

/// Initial high score shown on the title screen.
pub const DEFAULT_HI_SCORE: u32 = 20000;

/// Current schema version of the saved settings.
pub const STORE_VERSION: u32 = 0;

/// Outcome of one finished game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameResult {
    /// Stage the game ended on.
    pub stage_name: String,
    /// Final scores of the players.
    pub scores: Vec<u32>,
    /// Whether the game was cleared.
    pub cleared: bool,
    /// Whether each player was on autopilot.
    pub autopilot: Vec<bool>,
}

/// Last finished game for the game-over and title screens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastGame {
    /// The finished game.
    pub result: GameResult,
    /// Whether the game set a new high score.
    pub new_hi_score: bool,
}

/// Fields saved between sessions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistedState {
    /// User-made stages.
    #[serde(default)]
    pub custom_stages: Vec<RawStageConfig>,
    /// Key bindings of both players.
    #[serde(default)]
    pub bindings: Bindings,
    /// All-time high score.
    #[serde(default = "default_hi_score")]
    pub hi_score: u32,
    /// Whether idle players are driven by the AI.
    #[serde(default = "default_autopilot")]
    pub autopilot: bool,
}

/// Default high score of the settings file.
fn default_hi_score() -> u32 {
    DEFAULT_HI_SCORE
}

/// Default autopilot setting of the settings file.
fn default_autopilot() -> bool {
    true
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            custom_stages: Vec::new(),
            bindings: Bindings::default(),
            hi_score: DEFAULT_HI_SCORE,
            autopilot: true,
        }
    }
}

/// Versioned envelope of the saved settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersistedStore {
    /// Schema version of the saved data.
    pub version: u32,
    /// Saved fields.
    pub state: PersistedState,
}

impl Default for PersistedStore {
    fn default() -> Self {
        Self {
            version: STORE_VERSION,
            state: PersistedState::default(),
        }
    }
}

/// Shared UI state of the application.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct UiStore {
    /// Last finished game; not persisted.
    pub last_game: Option<LastGame>,
    /// All-time high score.
    pub hi_score: u32,
    /// Stage currently edited; not persisted.
    pub editor_content: Option<RawStageConfig>,
    /// User-made stages.
    pub custom_stages: Vec<RawStageConfig>,
    /// Key bindings of both players.
    pub bindings: Bindings,
    /// Whether idle players are driven by the AI.
    pub autopilot: bool,
}

impl Default for UiStore {
    fn default() -> Self {
        Self {
            last_game: None,
            hi_score: DEFAULT_HI_SCORE,
            editor_content: None,
            custom_stages: Vec::new(),
            bindings: Bindings::default(),
            autopilot: true,
        }
    }
}

impl UiStore {
    /// Binds one action of one player; false for an unknown player.
    pub fn set_binding(
        &mut self,
        player: usize,
        action: Action,
        code: bc_core::systems::input::KeyCode,
    ) -> bool {
        self.bindings.set(player, action, code)
    }

    /// Restores both default keymaps.
    pub fn reset_bindings(&mut self) {
        self.bindings.reset();
    }

    /// Turns autopilot on or off.
    pub fn set_autopilot(&mut self, enabled: bool) {
        self.autopilot = enabled;
    }

    /// Records a finished game, updating the hi-score and its marker.
    pub fn finish_game(&mut self, result: GameResult) {
        let previous = self.hi_score;
        self.hi_score = next_hi_score(self.hi_score, &result.scores);
        self.last_game = Some(LastGame {
            result,
            new_hi_score: self.hi_score > previous,
        });
        bevy::log::debug!(
            hi_score = self.hi_score,
            new = self
                .last_game
                .as_ref()
                .is_some_and(|game| game.new_hi_score),
            "game finished"
        );
    }

    /// Updates only the hi-score, keeping the last game (used by LAN games).
    pub fn record_scores(&mut self, scores: &[u32]) {
        self.hi_score = next_hi_score(self.hi_score, scores);
    }

    /// Stores or clears the stage being edited.
    pub fn set_editor_content(&mut self, stage: Option<RawStageConfig>) {
        self.editor_content = stage;
    }

    /// Inserts a custom stage, replacing a same-named one in place.
    pub fn add_custom_stage(&mut self, stage: RawStageConfig) {
        match self
            .custom_stages
            .iter()
            .position(|existing| existing.name == stage.name)
        {
            Some(index) => self.custom_stages[index] = stage,
            None => self.custom_stages.push(stage),
        }
    }

    /// Removes every custom stage with the name.
    pub fn delete_custom_stage(&mut self, name: &str) {
        self.custom_stages.retain(|stage| stage.name != name);
    }

    /// Fields that survive a session.
    pub fn persisted(&self) -> PersistedStore {
        PersistedStore {
            version: STORE_VERSION,
            state: PersistedState {
                custom_stages: self.custom_stages.clone(),
                bindings: self.bindings.clone(),
                hi_score: self.hi_score,
                autopilot: self.autopilot,
            },
        }
    }

    /// Applies saved fields over the current values.
    ///
    /// Missing fields in the file already fell back to their defaults while
    /// parsing, so a partial file merges cleanly when this runs at startup.
    /// A file with another schema version is ignored.
    pub fn apply_persisted(&mut self, persisted: PersistedStore) {
        if persisted.version != STORE_VERSION {
            bevy::log::warn!(version = persisted.version, "unknown settings version");
            return;
        }
        self.custom_stages = persisted.state.custom_stages;
        self.bindings = persisted.state.bindings;
        self.hi_score = persisted.state.hi_score;
        self.autopilot = persisted.state.autopilot;
    }

    /// Serializes the saved fields to RON.
    pub fn to_ron(&self) -> Result<String, ron::Error> {
        ron::ser::to_string_pretty(&self.persisted(), ron::ser::PrettyConfig::default())
    }

    /// Parses saved fields from RON over the defaults.
    pub fn from_ron(text: &str) -> Result<Self, ron::error::SpannedError> {
        let persisted: PersistedStore = ron::from_str(text)?;
        let mut store = Self::default();
        store.apply_persisted(persisted);
        Ok(store)
    }

    /// Loads from a settings file, falling back to the defaults when the file
    /// is absent or invalid.
    pub fn load_or_default(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_ron(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    /// Saves the settings fields to a RON file.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = self.to_ron().map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }
}

/// Highest score of a list, keeping the current one.
pub fn next_hi_score(hi_score: u32, scores: &[u32]) -> u32 {
    scores.iter().copied().fold(hi_score, u32::max)
}

/// Six-character right-aligned score text; zero shows two digits and wider
/// values are never truncated.
pub fn format_score(score: u32) -> String {
    let text = if score == 0 {
        String::from("00")
    } else {
        score.to_string()
    };
    format!("{text:>6}")
}

/// Milliseconds elapsed since the UI animation clock started.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct AnimationClock {
    elapsed: f64,
}

impl AnimationClock {
    /// Elapsed milliseconds.
    pub fn elapsed(&self) -> f64 {
        self.elapsed
    }

    /// Adds a frame delta in milliseconds.
    pub fn advance(&mut self, delta: f64) {
        self.elapsed += delta;
    }
}

/// Advances the animation clock with the frame delta.
fn advance_animation_clock(time: Res<Time>, mut clock: ResMut<AnimationClock>) {
    clock.advance(time.delta_secs_f64() * 1000.0);
}

/// UI store plugin.
#[derive(Debug, Clone, Copy, Default)]
pub struct StorePlugin;

impl Plugin for StorePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiStore>()
            .init_resource::<AnimationClock>()
            .add_systems(Update, advance_animation_clock);
    }
}

#[cfg(test)]
#[path = "../tests/unit/store.rs"]
mod tests;
