//! Game session: cross-stage player state and stage-flow phases.

pub mod curtain;

use crate::constants::INITIAL_LIVES;
use crate::map::ParsedStage;
use crate::rng::SeededRng;
use crate::statistics::{StatisticsAnimation, StatisticsView};
use crate::systems::input::PlayerControls;
use crate::types::{AudioPort, Point, TankColor, TankLevel};
use curtain::{curtain_progress, GAMEOVER_RISE_DURATION};

/// Phase of a whole game session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SessionPhase {
    /// Curtain animation before a stage starts.
    #[default]
    Enter,
    /// Battle is running.
    Playing,
    /// End-of-stage statistics screen.
    Statistics,
    /// Game over screen.
    Gameover,
    /// Terminal phase, nothing else happens.
    Ended,
}

/// Who drives a player tank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pilot {
    /// Human keyboard control.
    #[default]
    Human,
    /// Computer autopilot.
    Autopilot,
}

/// State that persists across stages for one player.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerState {
    /// Key binding of this player.
    pub control: PlayerControls,
    /// Tank palette.
    pub color: TankColor,
    /// Where this player's tank spawns.
    pub spawn_pos: Point,
    /// Spare tanks left; one is consumed when a tank spawns.
    pub lives: u32,
    /// Accumulated score.
    pub score: u32,
    /// Level queued for the next stage spawn, which then costs no life.
    pub reserved_tank_level: Option<TankLevel>,
    /// Whether the player is human-controlled or on autopilot.
    pub pilot: Pilot,
    /// Milliseconds without input while controllable.
    pub idle_time: f64,
    /// Whether any bound key was pressed since this stage started.
    pub touched_this_stage: bool,
}

/// Start-time configuration of one player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerConfig {
    /// Key binding of this player.
    pub control: PlayerControls,
    /// Tank palette.
    pub color: TankColor,
    /// Where this player's tank spawns.
    pub spawn_pos: Point,
}

impl PlayerState {
    /// Creates a fresh state from a start-time configuration.
    fn from_config(config: PlayerConfig) -> Self {
        tracing::trace!(?config, "player state created");
        Self {
            control: config.control,
            color: config.color,
            spawn_pos: config.spawn_pos,
            lives: INITIAL_LIVES,
            score: 0,
            reserved_tank_level: None,
            pilot: Pilot::Human,
            idle_time: 0.0,
            touched_this_stage: false,
        }
    }
}

/// Options fixed at game start and shared by the whole session.
#[derive(Debug)]
pub struct SessionOptions {
    /// Whether idle players may be taken over by the autopilot.
    pub autopilot: bool,
    /// The single random stream shared by every consumer of the session.
    pub random: SeededRng,
}

impl SessionOptions {
    /// Creates session options.
    pub fn new(autopilot: bool, random: SeededRng) -> Self {
        tracing::trace!(autopilot, "session options created");
        Self { autopilot, random }
    }
}

/// One whole game: the stage list, the persistent players and the flow
/// between battle, statistics and game over.
pub struct GameSession<'a> {
    /// All stages of the game in play order.
    pub stages: Vec<ParsedStage>,
    /// Index of the current stage, stored without bounds check.
    pub stage_index: usize,
    /// Persistent per-player state, in player order.
    pub players: Vec<PlayerState>,
    /// Fixed options shared with every battle scene.
    pub options: SessionOptions,
    /// Output port for sound effects.
    pub audio: &'a mut dyn AudioPort,
    /// Running statistics animation, when on that screen.
    pub statistics_animation: Option<StatisticsAnimation>,
    /// Per-player autopilot flags captured when the stage result was decided.
    pub stage_end_autopilot: Option<Vec<bool>>,
    /// Milliseconds left before the statistics screen after a result.
    pub ending_timer: Option<f64>,
    /// Whether the final stage was cleared.
    pub cleared: bool,
    phase: SessionPhase,
    phase_time: f64,
}

impl<'a> GameSession<'a> {
    /// Creates a session starting at `start_stage_index`.
    ///
    /// Every player starts with [`INITIAL_LIVES`] spare tanks, zero score, no
    /// reserved level and the human pilot.
    pub fn new(
        stages: Vec<ParsedStage>,
        configs: Vec<PlayerConfig>,
        start_stage_index: usize,
        options: SessionOptions,
        audio: &'a mut dyn AudioPort,
    ) -> Self {
        tracing::debug!(
            stages = stages.len(),
            players = configs.len(),
            start_stage_index,
            "game session created"
        );
        Self {
            stages,
            stage_index: start_stage_index,
            players: configs.into_iter().map(PlayerState::from_config).collect(),
            options,
            audio,
            statistics_animation: None,
            stage_end_autopilot: None,
            ending_timer: None,
            cleared: false,
            phase: SessionPhase::Enter,
            phase_time: 0.0,
        }
    }

    /// Current phase.
    pub fn phase(&self) -> SessionPhase {
        self.phase
    }

    /// Milliseconds spent in the current phase.
    pub fn phase_time(&self) -> f64 {
        self.phase_time
    }

    /// Switches phase and resets the phase time.
    pub fn enter_phase(&mut self, phase: SessionPhase) {
        tracing::debug!(?phase, "session phase changed");
        self.phase = phase;
        self.phase_time = 0.0;
    }

    /// Current stage, or `None` when the index is out of range.
    pub fn stage(&self) -> Option<&ParsedStage> {
        self.stages.get(self.stage_index)
    }

    /// Statistics view while on the statistics screen.
    pub fn statistics(&self) -> Option<&StatisticsView> {
        self.statistics_animation
            .as_ref()
            .map(StatisticsAnimation::view)
    }

    /// Whether the HUD is shown: only during the battle.
    pub fn hud_visible(&self) -> bool {
        self.phase == SessionPhase::Playing
    }

    /// Progress of the rising GAME OVER text, clamped to 1.
    pub fn gameover_progress(&self) -> f64 {
        if self.phase == SessionPhase::Gameover {
            (self.phase_time / GAMEOVER_RISE_DURATION).min(1.0)
        } else {
            0.0
        }
    }

    /// Player scores in player index order.
    pub fn scores(&self) -> Vec<u32> {
        self.players.iter().map(|player| player.score).collect()
    }

    /// How much of the screen the curtain covers, from 0 to 1.
    pub fn curtain(&self) -> f64 {
        curtain_progress(self.phase, self.phase_time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::TerrainMap;
    use crate::statistics::empty_counts;
    use crate::systems::input::KeyCode;
    use crate::types::SoundName;

    #[derive(Default)]
    struct RecordingAudio {
        sounds: Vec<SoundName>,
    }

    impl AudioPort for RecordingAudio {
        fn play(&mut self, name: SoundName) {
            self.sounds.push(name);
        }
    }

    fn controls() -> PlayerControls {
        PlayerControls::new(
            KeyCode::new(1),
            KeyCode::new(2),
            KeyCode::new(3),
            KeyCode::new(4),
            KeyCode::new(5),
        )
    }

    fn config() -> PlayerConfig {
        PlayerConfig {
            control: controls(),
            color: TankColor::Yellow,
            spawn_pos: Point { x: 64.0, y: 192.0 },
        }
    }

    fn stage(name: &str) -> ParsedStage {
        ParsedStage {
            name: String::from(name),
            difficulty: 1,
            terrain: TerrainMap::new(),
            bots: Vec::new(),
        }
    }

    fn session<'a>(audio: &'a mut RecordingAudio) -> GameSession<'a> {
        GameSession::new(
            vec![stage("Stage 1")],
            vec![config()],
            0,
            SessionOptions::new(true, SeededRng::new(1)),
            audio,
        )
    }

    #[test]
    fn test_starts_in_enter_phase() {
        let mut audio = RecordingAudio::default();
        let session = session(&mut audio);
        assert_eq!(session.phase(), SessionPhase::Enter);
        assert_eq!(session.phase_time(), 0.0);
    }

    #[test]
    fn test_enter_phase_resets_time() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        session.phase_time = 120.0;
        session.enter_phase(SessionPhase::Playing);
        assert_eq!(session.phase(), SessionPhase::Playing);
        assert_eq!(session.phase_time(), 0.0);
    }

    #[test]
    fn test_config_maps_to_initial_state() {
        let mut audio = RecordingAudio::default();
        let session = session(&mut audio);
        let player = &session.players[0];
        assert_eq!(player.control, controls());
        assert_eq!(player.color, TankColor::Yellow);
        assert_eq!(player.spawn_pos, Point { x: 64.0, y: 192.0 });
        assert_eq!(player.lives, INITIAL_LIVES);
        assert_eq!(player.score, 0);
        assert_eq!(player.reserved_tank_level, None);
        assert_eq!(player.pilot, Pilot::Human);
        assert_eq!(player.idle_time, 0.0);
        assert!(!player.touched_this_stage);
    }

    #[test]
    fn test_options_are_stored() {
        let mut audio = RecordingAudio::default();
        let session = GameSession::new(
            vec![stage("Stage 1")],
            vec![config()],
            0,
            SessionOptions::new(true, SeededRng::new(7)),
            &mut audio,
        );
        assert!(session.options.autopilot);
        let value = session.options.random.clone().next_f64();
        assert!((0.0..1.0).contains(&value));
    }

    #[test]
    fn test_stage_by_index_and_out_of_range() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        assert_eq!(
            session.stage().map(|stage| stage.name.as_str()),
            Some("Stage 1")
        );
        session.stage_index = 5;
        assert!(session.stage().is_none());
    }

    #[test]
    fn test_statistics_getter() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        assert_eq!(session.statistics(), None);
        session.statistics_animation = Some(StatisticsAnimation::new(
            String::from("Stage 1"),
            &[empty_counts(0)],
            vec![false],
        ));
        let view = session.statistics().expect("statistics are shown");
        assert_eq!(view.stage_name, "Stage 1");
    }

    #[test]
    fn test_hud_visible_only_while_playing() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        assert!(!session.hud_visible());
        session.enter_phase(SessionPhase::Playing);
        assert!(session.hud_visible());
        session.enter_phase(SessionPhase::Statistics);
        assert!(!session.hud_visible());
    }

    #[test]
    fn test_gameover_progress_clamps() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        assert_eq!(session.gameover_progress(), 0.0);
        session.enter_phase(SessionPhase::Gameover);
        session.phase_time = GAMEOVER_RISE_DURATION / 2.0;
        assert_eq!(session.gameover_progress(), 0.5);
        session.phase_time = GAMEOVER_RISE_DURATION * 3.0;
        assert_eq!(session.gameover_progress(), 1.0);
    }

    #[test]
    fn test_scores_in_player_order() {
        let mut audio = RecordingAudio::default();
        let mut session = GameSession::new(
            vec![stage("Stage 1")],
            vec![config(), config()],
            0,
            SessionOptions::new(false, SeededRng::new(1)),
            &mut audio,
        );
        session.players[0].score = 100;
        session.players[1].score = 250;
        assert_eq!(session.scores(), vec![100, 250]);
    }
}
