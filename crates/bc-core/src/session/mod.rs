//! Game session: cross-stage player state and stage-flow phases.

pub mod curtain;

use crate::constants::{AUTOPILOT_IDLE_MS, AUTOPILOT_START_MS, INITIAL_LIVES};
use crate::map::ParsedStage;
use crate::rng::SeededRng;
use crate::scene::{BattleScene, LoseReason, StageStatus};
use crate::statistics::{StatisticsAnimation, StatisticsView};
use crate::systems::input::{InputState, PlayerControls};
use crate::types::{AudioPort, Point, SoundName, TankColor, TankLevel};
use curtain::{
    curtain_progress, DEAD_DELAY, ENTER_END, GAMEOVER_END, GAMEOVER_RISE_DURATION, MAP_LOAD_AT,
    WON_DELAY,
};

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
    /// Battle scene of the current stage, once its map was loaded.
    pub scene: Option<BattleScene>,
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
            scene: None,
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

    /// Updates player pilots for one tick.
    ///
    /// Does nothing when autopilot is disabled or the session ended. Any
    /// touched or held key reclaims human control and resets idle time.
    /// Otherwise idle time accumulates only while the battle is counting
    /// (playing phase, scene still playing, controllable slot) and the
    /// autopilot takes over at 2000 ms, or 5000 ms once the player touched
    /// this stage. Takeover is one-way until a key is pressed.
    pub fn update_pilots(&mut self, delta: f64, input: &dyn InputState) {
        if !self.options.autopilot || self.phase == SessionPhase::Ended {
            return;
        }
        let counting = self.phase == SessionPhase::Playing
            && self
                .scene
                .as_ref()
                .is_some_and(|scene| scene.status == StageStatus::Playing);
        for index in 0..self.players.len() {
            let control = self.players[index].control;
            if input.touched(&control) || input.held(&control) {
                self.players[index].pilot = Pilot::Human;
                self.players[index].idle_time = 0.0;
                if self.phase == SessionPhase::Playing {
                    self.players[index].touched_this_stage = true;
                }
                continue;
            }
            if self.players[index].pilot == Pilot::Autopilot || !counting {
                continue;
            }
            if !self
                .scene
                .as_ref()
                .is_some_and(|scene| scene.controllable(index))
            {
                continue;
            }
            self.players[index].idle_time += delta;
            let limit = if self.players[index].touched_this_stage {
                AUTOPILOT_IDLE_MS
            } else {
                AUTOPILOT_START_MS
            };
            if self.players[index].idle_time >= limit {
                self.players[index].pilot = Pilot::Autopilot;
                tracing::debug!(player = index, "autopilot takeover");
            }
        }
    }

    /// Builds the battle scene of the current stage.
    ///
    /// The parsed terrain and the already-expanded bot roster are copied. An
    /// out-of-range stage index is logged and leaves the scene untouched
    /// instead of crashing.
    pub fn load_stage(&mut self) {
        let Some(stage) = self.stages.get(self.stage_index) else {
            tracing::error!(
                stage_index = self.stage_index,
                "stage index out of range, no scene loaded"
            );
            return;
        };
        let terrain = stage.terrain.clone();
        let bots = stage.bots.clone();
        let player_count = self.players.len();
        let stage_number = self.stage_index as u32 + 1;
        self.scene = Some(BattleScene::new(terrain, bots, player_count, stage_number));
        tracing::debug!(stage_index = self.stage_index, stage_number, "stage loaded");
    }

    /// Enter-phase timeline for one tick.
    ///
    /// The caller is expected to have already added `delta` to the phase
    /// time (step ordering). The map loads once the map-load threshold is
    /// crossed, playing `stage_start`; at the end of the timeline the ending
    /// timer, stage-end autopilot, idle times and touched flags are reset,
    /// the scene starts and the session enters the playing phase. A large
    /// delta can do both in one tick.
    pub fn step_enter(&mut self, delta: f64) {
        let previous = self.phase_time - delta;
        if previous < MAP_LOAD_AT && self.phase_time >= MAP_LOAD_AT {
            tracing::trace!(phase_time = self.phase_time, "enter: map load threshold");
            self.audio.play(SoundName::StageStart);
            self.load_stage();
        }
        if self.phase_time >= ENTER_END {
            tracing::trace!(phase_time = self.phase_time, "enter: phase end");
            self.ending_timer = None;
            self.stage_end_autopilot = None;
            for player in &mut self.players {
                player.idle_time = 0.0;
                player.touched_this_stage = false;
            }
            if let Some(scene) = &mut self.scene {
                scene.start(&mut self.players);
            }
            self.enter_phase(SessionPhase::Playing);
        }
    }

    /// Advances the session by one fixed step.
    ///
    /// The phase time is added first, then pilots are updated, then the
    /// phase is dispatched. A transition inside the dispatch resets the
    /// phase time, discarding the increment of the transition tick.
    pub fn step(&mut self, delta: f64, input: &dyn InputState) {
        self.phase_time += delta;
        self.update_pilots(delta, input);
        match self.phase {
            SessionPhase::Enter => self.step_enter(delta),
            SessionPhase::Playing => self.step_playing(delta, input),
            SessionPhase::Statistics => self.step_statistics(delta),
            SessionPhase::Gameover => {
                if let Some(scene) = &mut self.scene {
                    scene.step(
                        delta,
                        input,
                        &mut self.players,
                        &mut self.options.random,
                        self.audio,
                    );
                }
                if self.phase_time >= GAMEOVER_END {
                    self.enter_phase(SessionPhase::Ended);
                }
            }
            SessionPhase::Ended => {}
        }
    }

    /// Steps the battle and turns its result into the next phase.
    fn step_playing(&mut self, delta: f64, input: &dyn InputState) {
        if let Some(scene) = &mut self.scene {
            scene.step(
                delta,
                input,
                &mut self.players,
                &mut self.options.random,
                self.audio,
            );
        }

        if self.ending_timer.is_none() {
            let Some(scene) = &self.scene else {
                return;
            };
            let status = scene.status;
            let lose_reason = scene.lose_reason;
            if status != StageStatus::Playing {
                self.stage_end_autopilot = Some(
                    self.players
                        .iter()
                        .map(|player| player.pilot == Pilot::Autopilot)
                        .collect(),
                );
            }
            match status {
                StageStatus::Won => self.ending_timer = Some(WON_DELAY),
                StageStatus::Lost => {
                    if lose_reason == Some(LoseReason::Eagle) {
                        self.start_gameover();
                        return;
                    }
                    self.ending_timer = Some(DEAD_DELAY);
                }
                StageStatus::Playing => {}
            }
            return;
        }

        if let Some(timer) = &mut self.ending_timer {
            *timer -= delta;
            if *timer <= 0.0 {
                self.start_statistics();
            }
        }
    }

    /// Opens the statistics screen for the finished stage.
    fn start_statistics(&mut self) {
        let Some(scene) = &self.scene else {
            return;
        };
        let Some(stage) = self.stages.get(self.stage_index) else {
            return;
        };
        let autopilot = self.stage_end_autopilot.clone().unwrap_or_default();
        self.statistics_animation = Some(StatisticsAnimation::new(
            stage.name.clone(),
            &scene.kill_info,
            autopilot,
        ));
        self.enter_phase(SessionPhase::Statistics);
        tracing::debug!(stage = self.stage_index, "statistics started");
    }

    /// Advances the statistics animation and then the stage flow.
    fn step_statistics(&mut self, delta: f64) {
        let audio = &mut *self.audio;
        let Some(animation) = &mut self.statistics_animation else {
            return;
        };
        animation.advance(delta, || audio.play(SoundName::Statistics1));
        if !animation.done() {
            return;
        }

        self.statistics_animation = None;
        let won = self
            .scene
            .as_ref()
            .is_some_and(|scene| scene.status == StageStatus::Won);
        if !won {
            self.start_gameover();
            return;
        }

        if let Some(scene) = &mut self.scene {
            scene.reserve_tanks(&mut self.players);
        }
        if self.stage_index + 1 < self.stages.len() {
            self.stage_index += 1;
            self.enter_phase(SessionPhase::Enter);
            tracing::debug!(stage = self.stage_index, "next stage");
            return;
        }
        self.cleared = true;
        self.enter_phase(SessionPhase::Ended);
        tracing::debug!("all stages cleared");
    }

    /// Plays the game-over sound and enters the game-over phase.
    fn start_gameover(&mut self) {
        self.audio.play(SoundName::GameOver);
        self.enter_phase(SessionPhase::Gameover);
        tracing::debug!("game over started");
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

    const UP: KeyCode = KeyCode::new(1);

    fn stage_with_bots(name: &str, bots: Vec<TankLevel>) -> ParsedStage {
        ParsedStage {
            name: String::from(name),
            difficulty: 1,
            terrain: TerrainMap::new(),
            bots,
        }
    }

    #[derive(Default)]
    struct PilotInput {
        touched: Vec<KeyCode>,
        held: Vec<KeyCode>,
    }

    impl InputState for PilotInput {
        fn last_pressed(&self, _codes: &[KeyCode]) -> Option<KeyCode> {
            None
        }

        fn consume_fire(&self, _code: KeyCode) -> bool {
            false
        }

        fn fire_pressed(&self, _controls: &PlayerControls) -> bool {
            false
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

        fn end_tick(&mut self) {}
    }

    fn playing_session<'a>(audio: &'a mut RecordingAudio) -> GameSession<'a> {
        let mut session = session(audio);
        session.enter_phase(SessionPhase::Playing);
        session.scene = Some(BattleScene::new(TerrainMap::new(), Vec::new(), 1, 1));
        session.scene.as_mut().expect("scene exists").player_slots[0].tank = Some(1);
        session
    }

    #[test]
    fn test_activity_reclaims_human_control() {
        let mut audio = RecordingAudio::default();
        let mut session = playing_session(&mut audio);
        session.players[0].pilot = Pilot::Autopilot;
        session.players[0].idle_time = 500.0;
        let input = PilotInput {
            touched: vec![UP],
            ..PilotInput::default()
        };
        session.update_pilots(16.0, &input);
        assert_eq!(session.players[0].pilot, Pilot::Human);
        assert_eq!(session.players[0].idle_time, 0.0);
        assert!(session.players[0].touched_this_stage);
    }

    #[test]
    fn test_takeover_after_start_limit() {
        let mut audio = RecordingAudio::default();
        let mut session = playing_session(&mut audio);
        session.players[0].idle_time = AUTOPILOT_START_MS - 1.0;
        session.update_pilots(1.0, &PilotInput::default());
        assert_eq!(session.players[0].pilot, Pilot::Autopilot);
    }

    #[test]
    fn test_takeover_after_touched_limit() {
        let mut audio = RecordingAudio::default();
        let mut session = playing_session(&mut audio);
        session.players[0].touched_this_stage = true;
        session.players[0].idle_time = AUTOPILOT_IDLE_MS - 1.0;
        session.update_pilots(1.0, &PilotInput::default());
        assert_eq!(session.players[0].pilot, Pilot::Autopilot);
    }

    #[test]
    fn test_no_accumulation_when_not_counting() {
        let mut audio = RecordingAudio::default();
        let mut session = playing_session(&mut audio);
        session.scene.as_mut().expect("scene exists").status = StageStatus::Won;
        session.update_pilots(100.0, &PilotInput::default());
        assert_eq!(session.players[0].idle_time, 0.0);
        assert_eq!(session.players[0].pilot, Pilot::Human);
    }

    #[test]
    fn test_no_accumulation_without_placed_tank() {
        let mut audio = RecordingAudio::default();
        let mut session = playing_session(&mut audio);
        session.scene.as_mut().expect("scene exists").player_slots[0].tank = None;
        session.update_pilots(100.0, &PilotInput::default());
        assert_eq!(session.players[0].idle_time, 0.0);
    }

    #[test]
    fn test_takeover_is_one_way() {
        let mut audio = RecordingAudio::default();
        let mut session = playing_session(&mut audio);
        session.players[0].pilot = Pilot::Autopilot;
        session.update_pilots(100_000.0, &PilotInput::default());
        assert_eq!(session.players[0].pilot, Pilot::Autopilot);
    }

    #[test]
    fn test_disabled_autopilot_never_takes_over() {
        let mut audio = RecordingAudio::default();
        let mut session = playing_session(&mut audio);
        session.options.autopilot = false;
        session.players[0].idle_time = AUTOPILOT_START_MS;
        session.update_pilots(100.0, &PilotInput::default());
        assert_eq!(session.players[0].pilot, Pilot::Human);
    }

    fn tick_enter(session: &mut GameSession<'_>, delta: f64) {
        session.phase_time += delta;
        session.step_enter(delta);
    }

    #[test]
    fn test_enter_waits_before_map_load() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        session.phase_time = MAP_LOAD_AT - 11.0;
        tick_enter(&mut session, 1.0);
        assert!(session.scene.is_none());
        assert!(audio.sounds.is_empty());
    }

    #[test]
    fn test_enter_loads_at_threshold() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        session.phase_time = MAP_LOAD_AT - 1.0;
        tick_enter(&mut session, 2.0);
        assert!(session.scene.is_some());
        let phase = session.phase();
        drop(session);
        assert_eq!(audio.sounds, vec![SoundName::StageStart]);
        assert_eq!(phase, SessionPhase::Enter);
    }

    #[test]
    fn test_enter_starts_playing_at_end() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        session.load_stage();
        session.phase_time = ENTER_END - 1.0;
        session.players[0].idle_time = 50.0;
        session.players[0].touched_this_stage = true;
        session.ending_timer = Some(10.0);
        session.stage_end_autopilot = Some(vec![true]);
        tick_enter(&mut session, 2.0);
        assert_eq!(session.phase(), SessionPhase::Playing);
        assert_eq!(session.phase_time(), 0.0);
        assert_eq!(session.players[0].idle_time, 0.0);
        assert!(!session.players[0].touched_this_stage);
        assert_eq!(session.ending_timer, None);
        assert_eq!(session.stage_end_autopilot, None);
        assert_eq!(session.players[0].lives, INITIAL_LIVES - 1);
    }

    #[test]
    fn test_enter_loads_and_starts_in_one_tick() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        tick_enter(&mut session, ENTER_END + 1.0);
        let phase = session.phase();
        let lives = session.players[0].lives;
        drop(session);
        assert_eq!(phase, SessionPhase::Playing);
        assert_eq!(audio.sounds, vec![SoundName::StageStart]);
        assert_eq!(lives, INITIAL_LIVES - 1);
    }

    #[test]
    fn test_load_stage_creates_scene() {
        let mut audio = RecordingAudio::default();
        let mut session = GameSession::new(
            vec![stage_with_bots(
                "Stage 1",
                vec![TankLevel::Basic, TankLevel::Fast],
            )],
            vec![config()],
            0,
            SessionOptions::new(false, SeededRng::new(1)),
            &mut audio,
        );
        session.load_stage();
        let scene = session.scene.as_ref().expect("scene exists");
        assert_eq!(scene.remaining_bot_count(), 2);
        assert_eq!(scene.player_slots.len(), 1);
        assert_eq!(scene.stage_number, 1);
    }

    #[test]
    fn test_load_stage_replaces_scene() {
        let mut audio = RecordingAudio::default();
        let mut session = GameSession::new(
            vec![stage("Stage 1"), stage("Stage 2")],
            vec![config()],
            0,
            SessionOptions::new(false, SeededRng::new(1)),
            &mut audio,
        );
        session.load_stage();
        assert_eq!(session.scene.as_ref().expect("scene").stage_number, 1);
        session.stage_index = 1;
        session.load_stage();
        assert_eq!(session.scene.as_ref().expect("scene").stage_number, 2);
    }

    #[test]
    fn test_load_stage_out_of_range_keeps_empty() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        session.stage_index = 9;
        session.load_stage();
        assert!(session.scene.is_none());
    }

    #[test]
    fn test_step_discards_transition_increment() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        session.phase_time = ENTER_END - 1.0;
        session.step(2.0, &PilotInput::default());
        assert_eq!(session.phase(), SessionPhase::Playing);
        assert_eq!(session.phase_time(), 0.0);
    }

    #[test]
    fn test_ended_phase_does_nothing() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        session.enter_phase(SessionPhase::Ended);
        session.step(16.0, &PilotInput::default());
        assert_eq!(session.phase(), SessionPhase::Ended);
        assert_eq!(session.phase_time(), 16.0);
    }

    #[test]
    fn test_playing_won_sets_delay_and_captures_pilot() {
        let mut audio = RecordingAudio::default();
        let mut session = playing_session(&mut audio);
        session.scene.as_mut().expect("scene").status = StageStatus::Won;
        session.step(16.0, &PilotInput::default());
        assert_eq!(session.ending_timer, Some(WON_DELAY));
        assert_eq!(session.stage_end_autopilot, Some(vec![false]));
    }

    #[test]
    fn test_playing_dead_sets_dead_delay() {
        let mut audio = RecordingAudio::default();
        let mut session = playing_session(&mut audio);
        session.players[0].lives = 0;
        let scene = session.scene.as_mut().expect("scene");
        scene.player_slots[0].tank = None;
        scene.remaining_bots.push_back(TankLevel::Basic);
        session.step(16.0, &PilotInput::default());
        assert_eq!(session.ending_timer, Some(DEAD_DELAY));
    }

    #[test]
    fn test_playing_eagle_loss_starts_gameover() {
        let mut audio = RecordingAudio::default();
        let mut session = playing_session(&mut audio);
        session
            .scene
            .as_mut()
            .expect("scene")
            .world
            .terrain
            .destroy_eagle();
        session.step(16.0, &PilotInput::default());
        let phase = session.phase();
        drop(session);
        assert_eq!(phase, SessionPhase::Gameover);
        assert!(audio.sounds.contains(&SoundName::GameOver));
    }

    #[test]
    fn test_ending_timer_starts_statistics() {
        let mut audio = RecordingAudio::default();
        let mut session = playing_session(&mut audio);
        session.scene.as_mut().expect("scene").status = StageStatus::Won;
        session.stage_end_autopilot = Some(vec![false]);
        session.ending_timer = Some(1.0);
        session.step(2.0, &PilotInput::default());
        assert_eq!(session.phase(), SessionPhase::Statistics);
        assert!(session.statistics_animation.is_some());
    }

    #[test]
    fn test_statistics_completion_advances_stage() {
        let mut audio = RecordingAudio::default();
        let mut session = GameSession::new(
            vec![stage("Stage 1"), stage("Stage 2")],
            vec![config()],
            0,
            SessionOptions::new(false, SeededRng::new(1)),
            &mut audio,
        );
        session.scene = Some(BattleScene::new(TerrainMap::new(), Vec::new(), 1, 1));
        session.scene.as_mut().expect("scene").status = StageStatus::Won;
        session.statistics_animation = Some(StatisticsAnimation::new(
            String::from("Stage 1"),
            &[empty_counts(0)],
            vec![false],
        ));
        session.enter_phase(SessionPhase::Statistics);
        session.step(100_000.0, &PilotInput::default());
        assert_eq!(session.stage_index, 1);
        assert_eq!(session.phase(), SessionPhase::Enter);
    }

    #[test]
    fn test_statistics_on_final_stage_clears() {
        let mut audio = RecordingAudio::default();
        let mut session = GameSession::new(
            vec![stage("Stage 1")],
            vec![config()],
            0,
            SessionOptions::new(false, SeededRng::new(1)),
            &mut audio,
        );
        session.scene = Some(BattleScene::new(TerrainMap::new(), Vec::new(), 1, 1));
        session.scene.as_mut().expect("scene").status = StageStatus::Won;
        session.statistics_animation = Some(StatisticsAnimation::new(
            String::from("Stage 1"),
            &[empty_counts(0)],
            vec![false],
        ));
        session.enter_phase(SessionPhase::Statistics);
        session.step(100_000.0, &PilotInput::default());
        assert!(session.cleared);
        assert_eq!(session.phase(), SessionPhase::Ended);
    }

    #[test]
    fn test_statistics_loss_starts_gameover() {
        let mut audio = RecordingAudio::default();
        let mut session = playing_session(&mut audio);
        session.scene.as_mut().expect("scene").status = StageStatus::Lost;
        session.statistics_animation = Some(StatisticsAnimation::new(
            String::from("Stage 1"),
            &[empty_counts(0)],
            vec![false],
        ));
        session.enter_phase(SessionPhase::Statistics);
        session.step(100_000.0, &PilotInput::default());
        let phase = session.phase();
        drop(session);
        assert_eq!(phase, SessionPhase::Gameover);
        assert!(audio.sounds.contains(&SoundName::GameOver));
    }

    #[test]
    fn test_gameover_ends_after_timeout() {
        let mut audio = RecordingAudio::default();
        let mut session = session(&mut audio);
        session.enter_phase(SessionPhase::Gameover);
        session.phase_time = GAMEOVER_END - 1.0;
        session.step(2.0, &PilotInput::default());
        assert_eq!(session.phase(), SessionPhase::Ended);
    }
}
