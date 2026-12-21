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
///
/// The session owns no audio port: the adapter lends one to every
/// [`GameSession::step`], like it does for the battle scene.
pub struct GameSession {
    /// All stages of the game in play order.
    pub stages: Vec<ParsedStage>,
    /// Index of the current stage, stored without bounds check.
    pub stage_index: usize,
    /// Persistent per-player state, in player order.
    pub players: Vec<PlayerState>,
    /// Fixed options shared with every battle scene.
    pub options: SessionOptions,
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

impl GameSession {
    /// Creates a session starting at `start_stage_index`.
    ///
    /// Every player starts with [`INITIAL_LIVES`] spare tanks, zero score, no
    /// reserved level and the human pilot.
    pub fn new(
        stages: Vec<ParsedStage>,
        configs: Vec<PlayerConfig>,
        start_stage_index: usize,
        options: SessionOptions,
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
    pub fn step_enter(&mut self, delta: f64, audio: &mut dyn AudioPort) {
        let previous = self.phase_time - delta;
        if previous < MAP_LOAD_AT && self.phase_time >= MAP_LOAD_AT {
            tracing::trace!(phase_time = self.phase_time, "enter: map load threshold");
            audio.play(SoundName::StageStart);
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
    /// phase time, discarding the increment of the transition tick. The
    /// adapter lends the audio port for the duration of the step.
    pub fn step(&mut self, delta: f64, input: &dyn InputState, audio: &mut dyn AudioPort) {
        self.phase_time += delta;
        self.update_pilots(delta, input);
        match self.phase {
            SessionPhase::Enter => self.step_enter(delta, audio),
            SessionPhase::Playing => self.step_playing(delta, input, audio),
            SessionPhase::Statistics => self.step_statistics(delta, audio),
            SessionPhase::Gameover => {
                if let Some(scene) = &mut self.scene {
                    scene.step(
                        delta,
                        input,
                        &mut self.players,
                        &mut self.options.random,
                        audio,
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
    fn step_playing(&mut self, delta: f64, input: &dyn InputState, audio: &mut dyn AudioPort) {
        if let Some(scene) = &mut self.scene {
            scene.step(
                delta,
                input,
                &mut self.players,
                &mut self.options.random,
                audio,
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
                        self.start_gameover(audio);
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
    fn step_statistics(&mut self, delta: f64, audio: &mut dyn AudioPort) {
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
            self.start_gameover(audio);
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
    fn start_gameover(&mut self, audio: &mut dyn AudioPort) {
        audio.play(SoundName::GameOver);
        self.enter_phase(SessionPhase::Gameover);
        tracing::debug!("game over started");
    }
}

#[cfg(test)]
#[path = "../../tests/unit/session/mod.rs"]
mod tests;
