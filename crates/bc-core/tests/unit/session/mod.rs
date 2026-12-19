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
