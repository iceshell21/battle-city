use super::*;
use crate::input::InputSample;
use bc_core::map::TerrainMap;
use bc_core::systems::input::{InputState, KeyCode};
use bc_core::types::{Direction, TankLevel, TankSide};

fn controls() -> PlayerControls {
    PlayerControls::new(
        KeyCode::new(1),
        KeyCode::new(2),
        KeyCode::new(3),
        KeyCode::new(4),
        KeyCode::new(5),
    )
}

fn stage(name: &str) -> ParsedStage {
    ParsedStage {
        name: String::from(name),
        difficulty: 1,
        terrain: TerrainMap::new(),
        bots: Vec::new(),
    }
}

#[derive(Default)]
struct RecordingAudio {
    sounds: Vec<SoundName>,
}

impl AudioPort for RecordingAudio {
    fn play(&mut self, name: SoundName) {
        self.sounds.push(name);
    }
}

fn host(stage_name: &str) -> HostBattle {
    HostBattle::new(
        vec![stage("1"), stage("2"), stage("3")],
        stage_name,
        controls(),
        42,
    )
}

fn advance(
    loop_: &mut GuestInputLoop,
    now: &mut f64,
    delta: f64,
    input: &mut InputManager,
    control: &PlayerControls,
) -> Vec<u8> {
    *now += delta;
    loop_.advance(*now, false, input, control)
}

#[test]
fn test_host_setup() {
    let local = controls();
    let battle = HostBattle::new(vec![stage("1"), stage("3"), stage("2")], "2", local, 9);
    let session = battle.session();
    assert_eq!(session.stage_index, 2);
    assert_eq!(session.stage().map(|stage| stage.name.as_str()), Some("2"));
    assert_eq!(session.players.len(), 2);
    assert_eq!(session.players[0].control, local);
    assert_eq!(session.players[0].color, TankColor::Yellow);
    assert_eq!(session.players[0].spawn_pos, PLAYER1_SPAWN);
    assert_eq!(session.players[1].control, REMOTE_CONTROL);
    assert_eq!(session.players[1].color, TankColor::Green);
    assert_eq!(session.players[1].spawn_pos, PLAYER2_SPAWN);
    assert!(!session.options.autopilot);
    assert_eq!(battle.input().ticks(), 0);
    assert!(!battle.paused());
    assert!(!battle.ended());

    let fallback = HostBattle::new(vec![stage("1"), stage("2")], "missing", local, 1);
    assert_eq!(fallback.session().stage_index, 0);
    assert_eq!(
        fallback.session().stage().map(|stage| stage.name.as_str()),
        Some("1")
    );
    assert_eq!(host_start_stage(&[], "missing"), 0);
    assert_eq!(host_players(local)[0].control, local);
    assert_eq!(host_players(local)[1].control, REMOTE_CONTROL);
}

#[test]
fn test_host_input_wiring() {
    let local = controls();
    let mut battle = HostBattle::new(vec![stage("1")], "1", local, 1);
    assert!(battle.input().manager().is_handled(local.up));
    assert!(battle.input().manager().is_handled(REMOTE_CONTROL.up));

    battle.input_mut().manager_mut().key_down(local.up);
    let sample = InputSample {
        direction: Some(Direction::Down),
        fire_held: true,
        fire_pressed: true,
    };
    assert_eq!(
        battle.handle_peer(&PeerWire::input(encode_input(&sample))),
        None
    );
    assert!(battle.input().manager().is_down(local.up));
    assert!(battle.input().manager().is_down(REMOTE_CONTROL.down));
    assert!(battle.input().manager().is_down(REMOTE_CONTROL.fire));
    assert!(battle.input().manager().fire_pressed(&REMOTE_CONTROL));
    assert_eq!(battle.handle_peer(&PeerWire::input(0)), None);
    assert!(!battle.input().manager().is_down(REMOTE_CONTROL.down));
    assert!(!battle.input().manager().is_down(REMOTE_CONTROL.fire));

    let withheld = PeerWire {
        t: String::from("i"),
        ..PeerWire::default()
    };
    assert_eq!(battle.handle_peer(&withheld), None);

    assert_eq!(
        battle.handle_peer(&PeerWire::pause(true)),
        Some(PeerWire::paused(Some(Role::Guest)))
    );
    assert_eq!(battle.pause_owner(), Some(Role::Guest));
    assert!(battle.paused());
    assert_eq!(battle.handle_peer(&PeerWire::pause(true)), None);
    battle
        .input_mut()
        .manager_mut()
        .key_down(REMOTE_CONTROL.left);
    assert_eq!(
        battle.handle_peer(&PeerWire::pause(false)),
        Some(PeerWire::paused(None))
    );
    assert!(!battle.paused());
    assert!(!battle.input().manager().is_down(local.up));
    assert!(!battle.input().manager().is_down(REMOTE_CONTROL.left));

    assert_eq!(
        battle.request_pause(PauseRequest::Toggle),
        Some(PeerWire::paused(Some(Role::Host)))
    );
    assert_eq!(
        battle.handle_peer(&PeerWire::pause(false)),
        None,
        "the guest cannot resume a host pause"
    );
    assert_eq!(battle.handle_peer(&PeerWire::pause(true)), None);
    assert_eq!(battle.pause_owner(), Some(Role::Host));
    assert_eq!(
        battle.request_pause(PauseRequest::MenuResume),
        Some(PeerWire::paused(None))
    );
    assert_eq!(battle.pause_owner(), None);
    assert_eq!(
        battle.handle_peer(&PeerWire {
            t: String::from("end"),
            ..PeerWire::default()
        }),
        None
    );
}

#[test]
fn test_host_step_audio() {
    let mut battle = host("1");
    let mut audio = RecordingAudio::default();
    for _ in 0..60 {
        battle.step(&mut audio);
    }
    assert_eq!(battle.input().ticks(), 60);
    assert!(battle.session().scene.is_some());
    assert_eq!(audio.sounds, vec![SoundName::StageStart]);

    let frame = battle.broadcast().expect("frame after steps");
    assert_eq!(frame.sounds, vec![SoundName::StageStart]);
    assert!(frame.scene.is_some());
    assert_eq!(audio.sounds, vec![SoundName::StageStart]);

    battle.step(&mut audio);
    let frame = battle.broadcast().expect("next frame");
    assert!(frame.sounds.is_empty());
    assert_eq!(battle.broadcast(), None);

    assert!(battle.request_pause(PauseRequest::Toggle).is_some());
    battle.step(&mut audio);
    assert_eq!(battle.input().ticks(), 61);
    assert_eq!(battle.broadcast(), None);
    assert_eq!(audio.sounds, vec![SoundName::StageStart]);
}

#[test]
fn test_host_broadcast_cadence() {
    let mut battle = host("1");
    let mut audio = RecordingAudio::default();
    let first = battle.broadcast().expect("initial frame before any step");
    assert!(first.scene.is_none());
    assert_eq!(battle.broadcast(), None, "no tick change");

    battle.step(&mut audio);
    battle.step(&mut audio);
    battle.step(&mut audio);
    assert_eq!(battle.input().ticks(), 3);
    let frame = battle.broadcast().expect("one frame for three steps");
    assert!(frame.scene.is_none());
    assert_eq!(battle.broadcast(), None);

    for _ in 0..50 {
        battle.step(&mut audio);
    }
    let frame = battle.broadcast().expect("scene frame");
    let scene = frame.scene.expect("scene");
    assert!(scene.map.is_some());

    assert!(battle.request_pause(PauseRequest::Toggle).is_some());
    battle.step(&mut audio);
    assert_eq!(battle.broadcast(), None, "no frames while paused");
    assert!(battle.request_pause(PauseRequest::MenuResume).is_some());
    battle.step(&mut audio);
    assert!(battle.broadcast().is_some());
}

#[test]
fn test_host_broadcast_overlays() {
    let mut battle = host("1");
    let mut audio = RecordingAudio::default();
    let initial = battle.render("battle", None).expect("initial frame");
    assert_eq!(initial.view.as_deref(), Some("battle"));
    assert_eq!(initial.statistics, None);
    assert_eq!(battle.render("battle", None), None);

    battle.step(&mut audio);
    let frame = battle.render("statistics", Some("stats-a")).expect("frame");
    assert_eq!(frame.view.as_deref(), Some("statistics"));
    assert_eq!(frame.statistics, Some(Some(String::from("stats-a"))));

    battle.step(&mut audio);
    battle.observe_view("battle");
    battle.observe_view("pause");
    battle.observe_statistics(Some("b1"));
    battle.observe_statistics(Some("b2"));
    let frame = battle.broadcast().expect("frame");
    assert_eq!(frame.view.as_deref(), Some("pause"));
    assert_eq!(frame.statistics, Some(Some(String::from("b2"))));

    battle.step(&mut audio);
    let frame = battle.render("pause", Some("b2")).expect("frame");
    assert_eq!(frame.view, None);
    assert_eq!(frame.statistics, None);

    battle.step(&mut audio);
    let frame = battle.render("pause", None).expect("frame");
    assert_eq!(frame.view, None);
    assert_eq!(frame.statistics, Some(None), "statistics clear is sent");
    battle.step(&mut audio);
    let frame = battle.render("pause", None).expect("frame");
    assert_eq!(frame.statistics, None, "repeated clear is omitted");

    battle.observe_view("battle");
    assert_eq!(
        battle.render("battle", None),
        None,
        "no broadcast without a new tick, pending stays"
    );
    battle.step(&mut audio);
    let frame = battle.broadcast().expect("frame");
    assert_eq!(frame.view.as_deref(), Some("battle"));
    assert_eq!(frame.statistics, None);
    battle.step(&mut audio);
    let frame = battle.broadcast().expect("frame");
    assert_eq!(frame.view, None, "pending view cleared after sending");
}

#[test]
fn test_host_end_once() {
    let mut battle = host("2");
    let mut audio = RecordingAudio::default();
    battle.session_mut().players[0].score = 300;
    battle.session_mut().players[1].score = 100;
    battle.session_mut().cleared = true;
    battle.session_mut().enter_phase(SessionPhase::Ended);
    battle.step(&mut audio);
    assert!(battle.ended());
    assert_eq!(battle.request_pause(PauseRequest::Toggle), None);
    assert_eq!(battle.handle_peer(&PeerWire::pause(true)), None);
    assert!(!battle.paused());

    let expected = LanResult {
        stage_name: String::from("2"),
        scores: vec![300, 100],
        cleared: true,
    };
    assert_eq!(battle.take_result(), Some(expected));
    assert_eq!(battle.take_result(), None);

    let ticks = battle.input().ticks();
    battle.step(&mut audio);
    assert_eq!(battle.input().ticks(), ticks + 1, "host keeps running");
    assert_eq!(battle.take_result(), None);
    assert_eq!(battle.request_pause(PauseRequest::Guest(true)), None);
}

#[test]
fn test_guest_input_loop() {
    let local = controls();
    let mut input = InputManager::new(&[local]);
    let mut loop_ = GuestInputLoop::new();
    assert!(!loop_.is_running());
    assert!(loop_.advance(STEP_MS, false, &mut input, &local).is_empty());

    loop_.start(0.0);
    loop_.start(999.0);
    assert!(loop_.is_running());
    assert!(loop_.advance(8.0, false, &mut input, &local).is_empty());
    assert!(loop_.advance(16.0, false, &mut input, &local).is_empty());
    input.key_down(local.up);
    assert_eq!(loop_.advance(17.0, false, &mut input, &local).len(), 1);
    loop_.stop();

    loop_.start(0.0);
    let mut now = 0.0;
    input.key_down(local.up);
    let first = advance(&mut loop_, &mut now, STEP_MS + 1.0, &mut input, &local);
    assert_eq!(first.len(), 1);
    let sample = decode_input(first[0]);
    assert_eq!(sample.direction, Some(Direction::Up));
    assert!(!sample.fire_held && !sample.fire_pressed);

    input.key_down(local.fire);
    let fired = advance(&mut loop_, &mut now, STEP_MS + 1.0, &mut input, &local);
    assert_eq!(fired.len(), 1);
    let sample = decode_input(fired[0]);
    assert_eq!(sample.direction, Some(Direction::Up));
    assert!(sample.fire_held && sample.fire_pressed);
    let held = advance(&mut loop_, &mut now, STEP_MS + 1.0, &mut input, &local);
    assert_eq!(held.len(), 1);
    let sample = decode_input(held[0]);
    assert!(sample.fire_held);
    assert!(!sample.fire_pressed);

    input.key_up(local.up);
    input.key_up(local.fire);
    let released = advance(&mut loop_, &mut now, STEP_MS + 1.0, &mut input, &local);
    assert_eq!(released.len(), 1);
    let sample = decode_input(released[0]);
    assert_eq!(sample.direction, None);
    assert!(!sample.fire_held && !sample.fire_pressed);

    loop_.stop();
    loop_.stop();
    assert!(!loop_.is_running());
    assert!(loop_
        .advance(now + STEP_MS * 10.0, false, &mut input, &local)
        .is_empty());

    loop_.start(0.0);
    let burst = loop_.advance(STEP_MS * 100.0, false, &mut input, &local);
    assert_eq!(burst.len(), 15, "clamped to 250 ms of steps");

    loop_.stop();
    loop_.start(5000.0);
    input.key_down(local.left);
    let restarted = loop_.advance(5000.0 + STEP_MS + 1.0, false, &mut input, &local);
    assert_eq!(restarted.len(), 1);
    assert_eq!(decode_input(restarted[0]).direction, Some(Direction::Left));
}

#[test]
fn test_guest_paused_drains_input() {
    let local = controls();
    let mut input = InputManager::new(&[local]);
    let mut loop_ = GuestInputLoop::new();
    loop_.start(0.0);
    input.key_down(local.up);
    input.key_down(local.fire);

    assert!(loop_
        .advance(STEP_MS + 1.0, true, &mut input, &local)
        .is_empty());
    assert!(loop_
        .advance(2.0 * STEP_MS + 2.0, true, &mut input, &local)
        .is_empty());

    let mut now = 2.0 * STEP_MS + 2.0;
    now += 5.0;
    assert!(
        loop_.advance(now, false, &mut input, &local).is_empty(),
        "paused steps drained the accumulator"
    );
    now += STEP_MS + 1.0;
    let samples = loop_.advance(now, false, &mut input, &local);
    assert_eq!(samples.len(), 1);
    let sample = decode_input(samples[0]);
    assert_eq!(sample.direction, Some(Direction::Up));
    assert!(sample.fire_held);
    assert!(!sample.fire_pressed, "paused drains still ended ticks");
}

#[test]
fn test_guest_render_loop() {
    let mut mirror = FrameMirror::default();
    let mut loop_ = GuestRenderLoop::new();
    assert_eq!(loop_.rendered_frames(), -1);
    let initial = loop_.frame(&mut mirror, true);
    assert!(initial.scene_rendered);
    assert!(initial.sounds.is_empty());
    assert_eq!(initial.view, None);
    assert_eq!(initial.statistics, None);
    assert_eq!(loop_.rendered_frames(), 0);
    assert_eq!(loop_.view(), None);
    assert_eq!(loop_.statistics(), None);

    let idle = loop_.frame(&mut mirror, true);
    assert!(!idle.scene_rendered);
    assert!(idle.sounds.is_empty());

    mirror.apply(&FrameMessage {
        scene: None,
        view: Some(String::from("battle")),
        statistics: Some(Some(String::from("page"))),
        sounds: vec![SoundName::Pause, SoundName::BulletShot],
    });
    let update = loop_.frame(&mut mirror, true);
    assert!(update.scene_rendered);
    assert_eq!(update.sounds, vec![SoundName::Pause, SoundName::BulletShot]);
    assert_eq!(update.view.as_deref(), Some("battle"));
    assert_eq!(update.statistics, Some(Some(String::from("page"))));
    assert_eq!(loop_.rendered_frames(), 1);
    assert_eq!(loop_.view(), Some("battle"));
    assert_eq!(loop_.statistics(), Some("page"));
    assert!(mirror.sounds.is_empty());

    let unchanged = loop_.frame(&mut mirror, true);
    assert!(!unchanged.scene_rendered);
    assert_eq!(unchanged.view, None);
    assert_eq!(unchanged.statistics, None);

    mirror.apply(&FrameMessage {
        statistics: Some(None),
        ..FrameMessage::default()
    });
    let cleared = loop_.frame(&mut mirror, true);
    assert!(cleared.scene_rendered);
    assert_eq!(cleared.statistics, Some(None));
    assert_eq!(cleared.view, None);
    assert_eq!(loop_.statistics(), None);

    mirror.apply(&FrameMessage {
        view: Some(String::from("statistics")),
        sounds: vec![SoundName::GameOver],
        ..FrameMessage::default()
    });
    let not_ready = loop_.frame(&mut mirror, false);
    assert!(!not_ready.scene_rendered);
    assert_eq!(not_ready.view.as_deref(), Some("statistics"));
    assert_eq!(not_ready.sounds, vec![SoundName::GameOver]);
    assert!(mirror.sounds.is_empty());
    assert_eq!(loop_.rendered_frames(), 2, "counter waits for the renderer");
    assert_eq!(loop_.view(), Some("statistics"));
    let ready = loop_.frame(&mut mirror, true);
    assert!(ready.scene_rendered);
    assert_eq!(ready.view, None);
    assert_eq!(loop_.rendered_frames(), 3);

    let mut pending = FrameMirror::default();
    pending.apply(&FrameMessage::default());
    let mut fresh = GuestRenderLoop::new();
    let waiting = fresh.frame(&mut pending, false);
    assert!(!waiting.scene_rendered);
    assert_eq!(fresh.rendered_frames(), -1);
    let first = fresh.frame(&mut pending, true);
    assert!(first.scene_rendered);
    assert_eq!(fresh.rendered_frames(), 1);
}

#[test]
fn test_latest_wins_input() {
    let local = controls();
    let mut battle = HostBattle::new(vec![stage("1")], "1", local, 5);
    let mut input = InputManager::new(&[local]);
    let mut loop_ = GuestInputLoop::new();
    loop_.start(0.0);
    input.key_down(local.up);
    let batch = loop_.advance(STEP_MS + 1.0, false, &mut input, &local);
    assert_eq!(batch.len(), 1);
    assert_eq!(battle.handle_peer(&PeerWire::input(batch[0])), None);
    assert!(battle.input().manager().is_down(REMOTE_CONTROL.up));

    let second = InputSample {
        direction: Some(Direction::Right),
        fire_held: true,
        fire_pressed: true,
    };
    assert_eq!(
        battle.handle_peer(&PeerWire::input(encode_input(&second))),
        None,
        "no acknowledgment"
    );
    assert!(!battle.input().manager().is_down(REMOTE_CONTROL.up));
    assert!(battle.input().manager().is_down(REMOTE_CONTROL.right));
    assert!(battle.input().manager().is_down(REMOTE_CONTROL.fire));
    assert!(battle.input().manager().fire_pressed(&REMOTE_CONTROL));

    let mut audio = RecordingAudio::default();
    battle.step(&mut audio);
    assert!(battle.input().manager().is_down(REMOTE_CONTROL.right));
    assert!(battle.input().manager().is_down(REMOTE_CONTROL.fire));
    assert!(!battle.input().manager().fire_pressed(&REMOTE_CONTROL));
    battle.step(&mut audio);
    assert!(battle.input().manager().is_down(REMOTE_CONTROL.right));
    assert_eq!(battle.handle_peer(&PeerWire::input(0)), None);
    assert!(!battle.input().manager().is_down(REMOTE_CONTROL.right));
    assert!(!battle.input().manager().is_down(REMOTE_CONTROL.fire));

    let frame = battle.broadcast().expect("snapshot");
    let wire = PeerWire::frame(frame);
    let encoded = wire.encode().expect("encode");
    assert!(!encoded.contains("ack"));
    assert!(!encoded.contains("seq"));
    assert!(!encoded.contains("tick"));
    assert!(encoded.contains("scene"));
    let message = wire.frame_message().expect("frame message");
    let mut mirror = FrameMirror::default();
    mirror.apply(&message);
    let mut render = GuestRenderLoop::new();
    let update = render.frame(&mut mirror, true);
    assert!(update.scene_rendered);
    assert_eq!(render.rendered_frames(), 1);
}

#[test]
fn test_remote_input_drives_second_player_tank() {
    let mut playing = stage("1");
    playing.bots = vec![TankLevel::Basic];
    let mut battle = HostBattle::new(vec![playing], "1", controls(), 1);
    let mut audio = RecordingAudio::default();
    for _ in 0..2000 {
        if battle
            .session()
            .scene
            .as_ref()
            .is_some_and(|scene| scene.controllable(1))
        {
            break;
        }
        battle.step(&mut audio);
    }
    assert!(battle
        .session()
        .scene
        .as_ref()
        .is_some_and(|scene| scene.controllable(1)));
    let scene = battle.session().scene.as_ref().expect("scene");
    let p2 = scene
        .world
        .tanks
        .iter()
        .find(|tank| tank.side == TankSide::Player && tank.color == TankColor::Green)
        .expect("green 2P tank");
    let p2_id = p2.id;
    let y0 = p2.y;

    for _ in 0..30 {
        battle.input_mut().apply_remote(&InputSample {
            direction: Some(Direction::Up),
            fire_held: false,
            fire_pressed: false,
        });
        battle.step(&mut audio);
    }
    let scene = battle.session().scene.as_ref().expect("scene");
    let p2 = scene
        .world
        .tanks
        .iter()
        .find(|tank| tank.id == p2_id)
        .expect("green 2P tank");
    assert!(p2.y < y0, "remote up should move the green tank up");

    battle.input_mut().apply_remote(&InputSample {
        direction: None,
        fire_held: false,
        fire_pressed: true,
    });
    battle.step(&mut audio);
    let scene = battle.session().scene.as_ref().expect("scene");
    assert!(scene
        .world
        .bullets
        .iter()
        .any(|bullet| bullet.tank_id == p2_id));
}

#[test]
fn test_pause_ui() {
    let local = controls();
    let idle = pause_ui(Role::Host, None, local);
    assert_eq!(idle, PauseUi::default());
    assert!(idle.menu.is_none() && idle.notice.is_none());
    assert!(!idle.awaiting_key);

    let host_owner = pause_ui(Role::Host, Some(Role::Host), local);
    let menu = host_owner.menu.expect("host menu");
    assert_eq!(menu.index, 0);
    assert_eq!(menu.items, vec!["resume", "leave room"]);
    assert_eq!(menu.control, local);
    assert_eq!(menu.first_player, 0);
    assert_eq!(host_owner.notice, None);
    assert!(!host_owner.awaiting_key);

    let guest_seeing = pause_ui(Role::Guest, Some(Role::Host), local);
    assert!(guest_seeing.menu.is_none());
    assert_eq!(guest_seeing.notice.as_deref(), Some("Ⅰp paused"));
    assert!(!guest_seeing.awaiting_key);

    let guest_owner = pause_ui(Role::Guest, Some(Role::Guest), local);
    let menu = guest_owner.menu.expect("guest menu");
    assert_eq!(menu.items, vec!["resume", "leave room"]);
    assert_eq!(menu.control, local);
    assert_eq!(menu.first_player, 1);
    assert_eq!(guest_owner.notice, None);
    assert!(!guest_owner.awaiting_key);

    let host_seeing = pause_ui(Role::Host, Some(Role::Guest), local);
    assert!(host_seeing.menu.is_none());
    assert_eq!(host_seeing.notice.as_deref(), Some("Ⅱp paused"));
    assert!(!host_seeing.awaiting_key);

    assert_eq!(
        LanPauseItem::ALL,
        [LanPauseItem::Resume, LanPauseItem::LeaveRoom]
    );
    assert_eq!(LanPauseItem::Resume.label(), "resume");
    assert_eq!(LanPauseItem::LeaveRoom.label(), "leave room");
}
