use super::*;
use crate::constants::{bot_spawn_interval, frame, N_SNOW, PLAYER2_SPAWN, SNOW_SLIDE_START};
use crate::map::TerrainMap;
use crate::statistics::{empty_counts, LevelCounts, StatisticsView};
use crate::systems::input::{InputManager, KeyCode};
use crate::types::{SoundName, TankSide};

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

fn session() -> GameSession {
    GameSession::new(
        vec![stage("Stage 1")],
        vec![config()],
        0,
        SessionOptions::new(true, SeededRng::new(1)),
    )
}

#[test]
fn test_starts_in_enter_phase() {
    let session = session();
    assert_eq!(session.phase(), SessionPhase::Enter);
    assert_eq!(session.phase_time(), 0.0);
}

#[test]
fn test_enter_phase_resets_time() {
    let mut session = session();
    session.phase_time = 120.0;
    session.enter_phase(SessionPhase::Playing);
    assert_eq!(session.phase(), SessionPhase::Playing);
    assert_eq!(session.phase_time(), 0.0);
}

#[test]
fn test_config_maps_to_initial_state() {
    let session = session();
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
    let session = GameSession::new(
        vec![stage("Stage 1")],
        vec![config()],
        0,
        SessionOptions::new(true, SeededRng::new(7)),
    );
    assert!(session.options.autopilot);
    let value = session.options.random.clone().next_f64();
    assert!((0.0..1.0).contains(&value));
}

#[test]
fn test_stage_by_index_and_out_of_range() {
    let mut session = session();
    assert_eq!(
        session.stage().map(|stage| stage.name.as_str()),
        Some("Stage 1")
    );
    session.stage_index = 5;
    assert!(session.stage().is_none());
}

#[test]
fn test_statistics_getter() {
    let mut session = session();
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
    let mut session = session();
    assert!(!session.hud_visible());
    session.enter_phase(SessionPhase::Playing);
    assert!(session.hud_visible());
    session.enter_phase(SessionPhase::Statistics);
    assert!(!session.hud_visible());
}

#[test]
fn test_gameover_progress_clamps() {
    let mut session = session();
    assert_eq!(session.gameover_progress(), 0.0);
    session.enter_phase(SessionPhase::Gameover);
    session.phase_time = GAMEOVER_RISE_DURATION / 2.0;
    assert_eq!(session.gameover_progress(), 0.5);
    session.phase_time = GAMEOVER_RISE_DURATION * 3.0;
    assert_eq!(session.gameover_progress(), 1.0);
}

#[test]
fn test_scores_in_player_order() {
    let mut session = GameSession::new(
        vec![stage("Stage 1")],
        vec![config(), config()],
        0,
        SessionOptions::new(false, SeededRng::new(1)),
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

fn playing_session() -> GameSession {
    let mut session = session();
    session.enter_phase(SessionPhase::Playing);
    session.scene = Some(BattleScene::new(TerrainMap::new(), Vec::new(), 1, 1));
    session.scene.as_mut().expect("scene exists").player_slots[0].tank = Some(1);
    session
}

#[test]
fn test_activity_reclaims_human_control() {
    let mut session = playing_session();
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
    let mut session = playing_session();
    session.players[0].idle_time = AUTOPILOT_START_MS - 1.0;
    session.update_pilots(1.0, &PilotInput::default());
    assert_eq!(session.players[0].pilot, Pilot::Autopilot);
}

#[test]
fn test_takeover_after_touched_limit() {
    let mut session = playing_session();
    session.players[0].touched_this_stage = true;
    session.players[0].idle_time = AUTOPILOT_IDLE_MS - 1.0;
    session.update_pilots(1.0, &PilotInput::default());
    assert_eq!(session.players[0].pilot, Pilot::Autopilot);
}

#[test]
fn test_no_accumulation_when_not_counting() {
    let mut session = playing_session();
    session.scene.as_mut().expect("scene exists").status = StageStatus::Won;
    session.update_pilots(100.0, &PilotInput::default());
    assert_eq!(session.players[0].idle_time, 0.0);
    assert_eq!(session.players[0].pilot, Pilot::Human);
}

#[test]
fn test_no_accumulation_without_placed_tank() {
    let mut session = playing_session();
    session.scene.as_mut().expect("scene exists").player_slots[0].tank = None;
    session.update_pilots(100.0, &PilotInput::default());
    assert_eq!(session.players[0].idle_time, 0.0);
}

#[test]
fn test_takeover_is_one_way() {
    let mut session = playing_session();
    session.players[0].pilot = Pilot::Autopilot;
    session.update_pilots(100_000.0, &PilotInput::default());
    assert_eq!(session.players[0].pilot, Pilot::Autopilot);
}

#[test]
fn test_disabled_autopilot_never_takes_over() {
    let mut session = playing_session();
    session.options.autopilot = false;
    session.players[0].idle_time = AUTOPILOT_START_MS;
    session.update_pilots(100.0, &PilotInput::default());
    assert_eq!(session.players[0].pilot, Pilot::Human);
}

fn tick_enter(session: &mut GameSession, delta: f64, audio: &mut RecordingAudio) {
    session.phase_time += delta;
    session.step_enter(delta, audio);
}

#[test]
fn test_enter_waits_before_map_load() {
    let mut audio = RecordingAudio::default();
    let mut session = session();
    session.phase_time = MAP_LOAD_AT - 11.0;
    tick_enter(&mut session, 1.0, &mut audio);
    assert!(session.scene.is_none());
    assert!(audio.sounds.is_empty());
}

#[test]
fn test_enter_loads_at_threshold() {
    let mut audio = RecordingAudio::default();
    let mut session = session();
    session.phase_time = MAP_LOAD_AT - 1.0;
    tick_enter(&mut session, 2.0, &mut audio);
    assert!(session.scene.is_some());
    assert_eq!(audio.sounds, vec![SoundName::StageStart]);
    assert_eq!(session.phase(), SessionPhase::Enter);
}

#[test]
fn test_enter_starts_playing_at_end() {
    let mut audio = RecordingAudio::default();
    let mut session = session();
    session.load_stage();
    session.phase_time = ENTER_END - 1.0;
    session.players[0].idle_time = 50.0;
    session.players[0].touched_this_stage = true;
    session.ending_timer = Some(10.0);
    session.stage_end_autopilot = Some(vec![true]);
    tick_enter(&mut session, 2.0, &mut audio);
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
    let mut session = session();
    tick_enter(&mut session, ENTER_END + 1.0, &mut audio);
    assert_eq!(session.phase(), SessionPhase::Playing);
    assert_eq!(audio.sounds, vec![SoundName::StageStart]);
    assert_eq!(session.players[0].lives, INITIAL_LIVES - 1);
}

#[test]
fn test_load_stage_creates_scene() {
    let mut session = GameSession::new(
        vec![stage_with_bots(
            "Stage 1",
            vec![TankLevel::Basic, TankLevel::Fast],
        )],
        vec![config()],
        0,
        SessionOptions::new(false, SeededRng::new(1)),
    );
    session.load_stage();
    let scene = session.scene.as_ref().expect("scene exists");
    assert_eq!(scene.remaining_bot_count(), 2);
    assert_eq!(scene.player_slots.len(), 1);
    assert_eq!(scene.stage_number, 1);
}

#[test]
fn test_load_stage_replaces_scene() {
    let mut session = GameSession::new(
        vec![stage("Stage 1"), stage("Stage 2")],
        vec![config()],
        0,
        SessionOptions::new(false, SeededRng::new(1)),
    );
    session.load_stage();
    assert_eq!(session.scene.as_ref().expect("scene").stage_number, 1);
    session.stage_index = 1;
    session.load_stage();
    assert_eq!(session.scene.as_ref().expect("scene").stage_number, 2);
}

#[test]
fn test_load_stage_out_of_range_keeps_empty() {
    let mut session = session();
    session.stage_index = 9;
    session.load_stage();
    assert!(session.scene.is_none());
}

#[test]
fn test_step_discards_transition_increment() {
    let mut audio = RecordingAudio::default();
    let mut session = session();
    session.phase_time = ENTER_END - 1.0;
    session.step(2.0, &PilotInput::default(), &mut audio);
    assert_eq!(session.phase(), SessionPhase::Playing);
    assert_eq!(session.phase_time(), 0.0);
}

#[test]
fn test_ended_phase_does_nothing() {
    let mut audio = RecordingAudio::default();
    let mut session = session();
    session.enter_phase(SessionPhase::Ended);
    session.step(16.0, &PilotInput::default(), &mut audio);
    assert_eq!(session.phase(), SessionPhase::Ended);
    assert_eq!(session.phase_time(), 16.0);
}

#[test]
fn test_playing_won_sets_delay_and_captures_pilot() {
    let mut audio = RecordingAudio::default();
    let mut session = playing_session();
    session.scene.as_mut().expect("scene").status = StageStatus::Won;
    session.step(16.0, &PilotInput::default(), &mut audio);
    assert_eq!(session.ending_timer, Some(WON_DELAY));
    assert_eq!(session.stage_end_autopilot, Some(vec![false]));
}

#[test]
fn test_playing_dead_sets_dead_delay() {
    let mut audio = RecordingAudio::default();
    let mut session = playing_session();
    session.players[0].lives = 0;
    let scene = session.scene.as_mut().expect("scene");
    scene.player_slots[0].tank = None;
    scene.remaining_bots.push_back(TankLevel::Basic);
    session.step(16.0, &PilotInput::default(), &mut audio);
    assert_eq!(session.ending_timer, Some(DEAD_DELAY));
}

#[test]
fn test_playing_eagle_loss_starts_gameover() {
    let mut audio = RecordingAudio::default();
    let mut session = playing_session();
    session
        .scene
        .as_mut()
        .expect("scene")
        .world
        .terrain
        .destroy_eagle();
    session.step(16.0, &PilotInput::default(), &mut audio);
    let phase = session.phase();
    drop(session);
    assert_eq!(phase, SessionPhase::Gameover);
    assert!(audio.sounds.contains(&SoundName::GameOver));
}

#[test]
fn test_ending_timer_starts_statistics() {
    let mut audio = RecordingAudio::default();
    let mut session = playing_session();
    session.scene.as_mut().expect("scene").status = StageStatus::Won;
    session.stage_end_autopilot = Some(vec![false]);
    session.ending_timer = Some(1.0);
    session.step(2.0, &PilotInput::default(), &mut audio);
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
    );
    session.scene = Some(BattleScene::new(TerrainMap::new(), Vec::new(), 1, 1));
    session.scene.as_mut().expect("scene").status = StageStatus::Won;
    session.statistics_animation = Some(StatisticsAnimation::new(
        String::from("Stage 1"),
        &[empty_counts(0)],
        vec![false],
    ));
    session.enter_phase(SessionPhase::Statistics);
    session.step(100_000.0, &PilotInput::default(), &mut audio);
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
    );
    session.scene = Some(BattleScene::new(TerrainMap::new(), Vec::new(), 1, 1));
    session.scene.as_mut().expect("scene").status = StageStatus::Won;
    session.statistics_animation = Some(StatisticsAnimation::new(
        String::from("Stage 1"),
        &[empty_counts(0)],
        vec![false],
    ));
    session.enter_phase(SessionPhase::Statistics);
    session.step(100_000.0, &PilotInput::default(), &mut audio);
    assert!(session.cleared);
    assert_eq!(session.phase(), SessionPhase::Ended);
}

#[test]
fn test_statistics_loss_starts_gameover() {
    let mut audio = RecordingAudio::default();
    let mut session = playing_session();
    session.scene.as_mut().expect("scene").status = StageStatus::Lost;
    session.statistics_animation = Some(StatisticsAnimation::new(
        String::from("Stage 1"),
        &[empty_counts(0)],
        vec![false],
    ));
    session.enter_phase(SessionPhase::Statistics);
    session.step(100_000.0, &PilotInput::default(), &mut audio);
    let phase = session.phase();
    drop(session);
    assert_eq!(phase, SessionPhase::Gameover);
    assert!(audio.sounds.contains(&SoundName::GameOver));
}

#[test]
fn test_gameover_ends_after_timeout() {
    let mut audio = RecordingAudio::default();
    let mut session = session();
    session.enter_phase(SessionPhase::Gameover);
    session.phase_time = GAMEOVER_END - 1.0;
    session.step(2.0, &PilotInput::default(), &mut audio);
    assert_eq!(session.phase(), SessionPhase::Ended);
}

const STEP_MS: f64 = 1000.0 / 60.0;

fn controls_p2() -> PlayerControls {
    PlayerControls::new(
        KeyCode::new(6),
        KeyCode::new(7),
        KeyCode::new(8),
        KeyCode::new(9),
        KeyCode::new(10),
    )
}

fn config_p2() -> PlayerConfig {
    PlayerConfig {
        control: controls_p2(),
        color: TankColor::Green,
        spawn_pos: PLAYER2_SPAWN,
    }
}

struct SessionHarness {
    session: GameSession,
    audio: RecordingAudio,
    input: InputManager,
}

impl SessionHarness {
    fn new(stages: Vec<ParsedStage>, configs: Vec<PlayerConfig>) -> Self {
        let controls: Vec<PlayerControls> = configs.iter().map(|config| config.control).collect();
        Self {
            session: GameSession::new(
                stages,
                configs,
                0,
                SessionOptions::new(false, SeededRng::new(1)),
            ),
            audio: RecordingAudio::default(),
            input: InputManager::new(&controls),
        }
    }

    fn single(stage: ParsedStage) -> Self {
        Self::new(vec![stage], vec![config()])
    }

    fn run(&mut self, ms: f64) {
        let mut elapsed = 0.0;
        while elapsed < ms {
            self.session.step(STEP_MS, &self.input, &mut self.audio);
            self.input.end_tick();
            elapsed += STEP_MS;
        }
    }

    fn run_until(&mut self, what: &str, condition: impl Fn(&GameSession) -> bool) {
        let mut steps = 0;
        while !condition(&self.session) {
            self.run(STEP_MS);
            steps += 1;
            assert!(steps < 10_000, "session never {what}");
        }
    }

    fn run_until_playing(&mut self) {
        self.run_until("reached playing", |session| {
            session.phase() == SessionPhase::Playing
        });
    }

    fn run_until_spawned(&mut self) {
        self.run_until("spawned player and bot", has_spawned);
    }
}

fn has_spawned(session: &GameSession) -> bool {
    let Some(scene) = session.scene.as_ref() else {
        return false;
    };
    let has_player = scene
        .world
        .tanks
        .iter()
        .any(|tank| tank.side == TankSide::Player && tank.alive);
    let has_bot = scene
        .world
        .tanks
        .iter()
        .any(|tank| tank.side == TankSide::Bot && tank.alive);
    has_player && has_bot
}

fn kill_all_bots(session: &mut GameSession) {
    let Some(scene) = session.scene.as_mut() else {
        return;
    };
    for tank in &mut scene.world.tanks {
        if tank.side == TankSide::Bot {
            tank.alive = false;
        }
    }
}

fn statistics_view(session: &GameSession) -> StatisticsView {
    session
        .statistics()
        .expect("statistics screen is shown")
        .clone()
}

fn record_bot_spawns(
    harness: &mut SessionHarness,
    ms: f64,
    spawn_xs: &mut Vec<f64>,
    seen: &mut Vec<u64>,
) {
    let mut elapsed = 0.0;
    while elapsed < ms {
        harness.run(STEP_MS);
        if let Some(scene) = harness.session.scene.as_mut() {
            scene.world.bullets.clear();
        }
        if let Some(scene) = harness.session.scene.as_ref() {
            for flicker in scene.flickers() {
                if flicker.tank.side == TankSide::Bot && !seen.contains(&flicker.id) {
                    seen.push(flicker.id);
                    spawn_xs.push(flicker.x());
                }
            }
        }
        elapsed += STEP_MS;
    }
}

#[test]
fn test_entry_curtain_sequence() {
    let mut harness = SessionHarness::single(stage_with_bots("Stage 1", vec![TankLevel::Basic]));
    assert_eq!(harness.session.phase(), SessionPhase::Enter);
    assert!(harness.session.scene.is_none());

    harness.run(250.0);
    let curtain = harness.session.curtain();
    assert!(
        curtain > 0.4 && curtain < 1.0,
        "curtain at 250 ms: {curtain}"
    );
    assert!(harness.session.scene.is_none());

    harness.run(600.0);
    assert_eq!(harness.session.curtain(), 1.0);
    assert!(harness.session.scene.is_some());
    assert!(harness.audio.sounds.contains(&SoundName::StageStart));
    assert!(harness
        .session
        .scene
        .as_ref()
        .expect("scene exists")
        .world
        .tanks
        .is_empty());

    harness.run_until_playing();
    assert_eq!(harness.session.curtain(), 0.0);
    assert!(harness.session.hud_visible());
    assert_eq!(harness.session.players[0].lives, 2);
}

#[test]
fn test_stage_clear_carries_level_and_score() {
    let mut harness = SessionHarness::new(
        vec![
            stage_with_bots("Stage 1", vec![TankLevel::Basic]),
            stage_with_bots("Stage 2", vec![TankLevel::Basic]),
        ],
        vec![config()],
    );
    harness.run_until_playing();
    harness.run_until_spawned();
    {
        let scene = harness.session.scene.as_mut().expect("scene exists");
        let player_id = scene.player_slots[0].tank.expect("player tank placed");
        let tank = scene
            .world
            .tanks
            .iter_mut()
            .find(|tank| tank.id == player_id)
            .expect("player tank in world");
        tank.level = TankLevel::Power;
    }
    harness.session.players[0].score = 1200;
    kill_all_bots(&mut harness.session);

    harness.run(3900.0);
    assert_eq!(harness.session.phase(), SessionPhase::Playing);
    harness.run(200.0);
    assert_eq!(harness.session.phase(), SessionPhase::Statistics);
    assert!(!harness.session.hud_visible());

    harness.run_until("left statistics", |session| {
        session.phase() != SessionPhase::Statistics
    });
    assert_eq!(harness.session.phase(), SessionPhase::Enter);
    assert_eq!(harness.session.stage_index, 1);
    assert_eq!(
        harness.session.players[0].reserved_tank_level,
        Some(TankLevel::Power)
    );

    harness.run_until_playing();
    harness.run_until_spawned();
    let scene = harness.session.scene.as_ref().expect("scene exists");
    let next_id = scene.player_slots[0].tank.expect("player tank placed");
    let next = scene
        .world
        .tanks
        .iter()
        .find(|tank| tank.id == next_id)
        .expect("player tank in world");
    assert_eq!(next.level, TankLevel::Power);
    assert_eq!(harness.session.players[0].lives, 2);
    assert_eq!(harness.session.players[0].score, 1200);
    assert_eq!(harness.session.players[0].reserved_tank_level, None);
}

#[test]
fn test_final_stage_clears_without_game_over() {
    let mut harness = SessionHarness::single(stage_with_bots("Stage 1", vec![TankLevel::Basic]));
    harness.run_until_playing();
    harness.run_until_spawned();
    kill_all_bots(&mut harness.session);

    harness.run(4100.0);
    harness.run_until("left statistics", |session| {
        session.phase() != SessionPhase::Statistics
    });
    assert_eq!(harness.session.phase(), SessionPhase::Ended);
    assert!(harness.session.cleared);
    assert!(!harness.audio.sounds.contains(&SoundName::GameOver));
}

#[test]
fn test_eagle_destruction_ends_in_gameover() {
    let mut harness = SessionHarness::single(stage_with_bots("Stage 1", vec![TankLevel::Basic]));
    harness.run_until_playing();
    harness
        .session
        .scene
        .as_mut()
        .expect("scene exists")
        .world
        .terrain
        .set_eagle_broken(true);

    harness.run(STEP_MS);
    assert_eq!(harness.session.phase(), SessionPhase::Gameover);
    assert!(harness.audio.sounds.contains(&SoundName::GameOver));
    assert!(harness.session.statistics().is_none());

    harness.run(1000.0);
    let progress = harness.session.gameover_progress();
    assert!(
        (progress - 0.5).abs() < 0.05,
        "gameover progress was {progress}"
    );
    harness.run(3900.0);
    assert_eq!(harness.session.phase(), SessionPhase::Gameover);
    harness.run(200.0);
    assert_eq!(harness.session.phase(), SessionPhase::Ended);
}

#[test]
fn test_statistics_reveal_sequence() {
    let mut harness = SessionHarness::single(stage_with_bots("Stage 1", vec![TankLevel::Basic]));
    harness.run_until_playing();
    harness.run_until_spawned();
    harness
        .session
        .scene
        .as_mut()
        .expect("scene exists")
        .kill_info[0]
        .fast = 3;
    kill_all_bots(&mut harness.session);

    harness.run(4000.0 + STEP_MS);
    assert_eq!(harness.session.phase(), SessionPhase::Statistics);
    assert_eq!(statistics_view(&harness.session).counts[0].basic, -1);

    harness.run(760.0);
    assert_eq!(statistics_view(&harness.session).counts[0].basic, 0);
    assert_eq!(statistics_view(&harness.session).counts[0].fast, -1);

    harness.run(400.0);
    assert_eq!(statistics_view(&harness.session).counts[0].fast, -1);
    harness.run_until("revealed the fast row", |session| {
        statistics_view(session).counts[0].fast != -1
    });
    assert_eq!(statistics_view(&harness.session).counts[0].fast, 1);
    harness.run(160.0);
    assert_eq!(statistics_view(&harness.session).counts[0].fast, 2);
    harness.run(160.0);
    assert_eq!(statistics_view(&harness.session).counts[0].fast, 3);
    assert!(!statistics_view(&harness.session).show_total);

    harness.run_until("revealed statistics total", |session| {
        statistics_view(session).show_total
    });
    assert_eq!(
        statistics_view(&harness.session).counts[0],
        LevelCounts {
            basic: 0,
            fast: 3,
            power: 0,
            armor: 0,
        }
    );
    let statistics_sounds = harness
        .audio
        .sounds
        .iter()
        .filter(|sound| **sound == SoundName::Statistics1)
        .count();
    assert_eq!(statistics_sounds, 7);
}

#[test]
fn test_spawn_flicker_timing() {
    let mut harness = SessionHarness::single(stage_with_bots("Stage 1", vec![TankLevel::Basic; 3]));
    harness.run_until_playing();

    harness.run(STEP_MS);
    {
        let scene = harness.session.scene.as_ref().expect("scene exists");
        assert!(scene.world.tanks.is_empty());
        assert_eq!(scene.flickers().len(), 2);
        assert_eq!(scene.remaining_bot_count(), 2);
    }

    harness.run(580.0);
    assert!(harness
        .session
        .scene
        .as_ref()
        .expect("scene exists")
        .world
        .tanks
        .is_empty());

    harness.run(50.0);
    {
        let scene = harness.session.scene.as_ref().expect("scene exists");
        let player_id = scene.player_slots[0].tank.expect("player tank placed");
        let player = scene
            .world
            .tanks
            .iter()
            .find(|tank| tank.id == player_id)
            .expect("player tank in world");
        assert!(player.helmet_duration > 0.0);
        assert!(!scene
            .world
            .tanks
            .iter()
            .any(|tank| tank.side == TankSide::Bot));
    }

    harness.run(320.0);
    let scene = harness.session.scene.as_ref().expect("scene exists");
    let bots = scene
        .world
        .tanks
        .iter()
        .filter(|tank| tank.side == TankSide::Bot)
        .count();
    assert_eq!(bots, 1);
}

#[test]
fn test_bot_spawn_cycle_and_cap() {
    let mut harness = SessionHarness::single(stage_with_bots("Stage 1", vec![TankLevel::Basic; 6]));
    harness.run_until_playing();
    let mut spawn_xs = Vec::new();
    let mut seen = Vec::new();

    record_bot_spawns(&mut harness, 3000.0, &mut spawn_xs, &mut seen);
    assert_eq!(spawn_xs, vec![96.0]);
    record_bot_spawns(&mut harness, 200.0, &mut spawn_xs, &mut seen);
    assert_eq!(spawn_xs, vec![96.0, 192.0]);
    record_bot_spawns(&mut harness, 3100.0, &mut spawn_xs, &mut seen);
    assert_eq!(spawn_xs, vec![96.0, 192.0, 0.0]);
    record_bot_spawns(&mut harness, 10_000.0, &mut spawn_xs, &mut seen);
    assert_eq!(spawn_xs, vec![96.0, 192.0, 0.0, 96.0]);
    let scene = harness.session.scene.as_ref().expect("scene exists");
    assert_eq!(scene.remaining_bot_count(), 2);
}

#[test]
fn test_bot_spawn_interval_formula() {
    assert!((bot_spawn_interval(1, false) - frame(186)).abs() < 1e-9);
    assert!((bot_spawn_interval(1, true) - frame(166)).abs() < 1e-9);
    assert!((bot_spawn_interval(35, false) - frame(50)).abs() < 1e-9);
    assert!((bot_spawn_interval(50, false) - frame(50)).abs() < 1e-9);
}

#[test]
fn test_last_life_spawning_is_not_loss() {
    let mut harness = SessionHarness::single(stage_with_bots("Stage 1", vec![TankLevel::Basic]));
    harness.session.players[0].lives = 1;
    harness.run_until_playing();
    assert_eq!(harness.session.players[0].lives, 0);
    harness.run(300.0);
    let scene = harness.session.scene.as_ref().expect("scene exists");
    assert_eq!(scene.status, StageStatus::Playing);
}

#[test]
fn test_two_player_borrows_life_with_fire() {
    let mut harness = SessionHarness::new(
        vec![stage_with_bots("Stage 1", vec![TankLevel::Basic])],
        vec![config(), config_p2()],
    );
    harness.run_until_playing();
    harness.run_until_spawned();
    harness.session.players[0].lives = 0;
    {
        let SessionHarness { session, audio, .. } = &mut harness;
        session
            .scene
            .as_mut()
            .expect("scene exists")
            .kill_player(0, audio);
    }

    harness.run(1000.0);
    {
        let scene = harness.session.scene.as_ref().expect("scene exists");
        assert!(scene.player_slots[0].flicker.is_none());
        assert_eq!(scene.status, StageStatus::Playing);
        assert_eq!(
            scene.can_borrow_life(&harness.session.players),
            vec![true, false]
        );
    }

    let fire = harness.session.players[0].control.fire;
    harness.input.key_down(fire);
    harness.run(STEP_MS);
    harness.input.key_up(fire);
    assert_eq!(harness.session.players[1].lives, 1);
    assert_eq!(harness.session.players[0].lives, 0);
    let scene = harness.session.scene.as_ref().expect("scene exists");
    assert!(scene.player_slots[0].flicker.is_some());
    assert_eq!(
        scene.can_borrow_life(&harness.session.players),
        vec![false, false]
    );
}

#[test]
fn test_snow_slides_in_session() {
    let mut snows = vec![false; N_SNOW * N_SNOW];
    for row in 9..=12 {
        snows[row * N_SNOW + 4] = true;
    }
    let terrain = TerrainMap::from_layers(
        Vec::new(),
        Vec::new(),
        Vec::new(),
        snows,
        Vec::new(),
        Some(Point { x: 96.0, y: 192.0 }),
    );
    let stage = ParsedStage {
        name: String::from("Stage 1"),
        difficulty: 1,
        terrain,
        bots: vec![TankLevel::Basic],
    };
    let mut harness = SessionHarness::single(stage);
    harness.run_until_playing();
    harness.run_until_spawned();
    let player_id = harness
        .session
        .scene
        .as_ref()
        .expect("scene exists")
        .player_slots[0]
        .tank
        .expect("player tank placed");
    let start_y = harness
        .session
        .scene
        .as_ref()
        .expect("scene exists")
        .world
        .tanks
        .iter()
        .find(|tank| tank.id == player_id)
        .expect("player tank in world")
        .y;

    let up = harness.session.players[0].control.up;
    harness.input.key_down(up);
    harness.run(STEP_MS);
    harness.input.key_up(up);
    assert!(harness.audio.sounds.contains(&SoundName::SnowSlide));

    harness.run(1000.0);
    let scene = harness.session.scene.as_ref().expect("scene exists");
    let tank = scene
        .world
        .tanks
        .iter()
        .find(|tank| tank.id == player_id)
        .expect("player tank in world");
    let moved = start_y - tank.y;
    assert!(
        (moved - (0.75 + SNOW_SLIDE_START)).abs() < 0.05,
        "upward displacement was {moved}"
    );
}
