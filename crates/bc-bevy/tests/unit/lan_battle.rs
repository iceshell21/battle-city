use super::*;
use bc_core::entities::flicker::FlickerShape;
use bc_core::map::{StageRegistry, TerrainMap};
use bc_core::session::SessionPhase;
use bc_core::types::{PowerUpName, TankColor, TankLevel};
use bc_lan::frame::{FlickerFrame, MapFrame, SceneFrame, ScorePopupFrame};
use bc_lan::{encode_input, FrameMessage, STEP_MS};
use bevy::input::keyboard::KeyCode as PhysicalKey;

use crate::input::PLAYER_1_CONTROLS;

struct SilentAudio;

impl AudioPort for SilentAudio {
    fn play(&mut self, _name: SoundName) {}
}

fn stages() -> Vec<ParsedStage> {
    let registry = StageRegistry::builtin().expect("builtin stages");
    crate::screens::battle::stage_sequence(&registry, &[])
}

fn sample_scene(id: u32, time: f64) -> SceneFrame {
    let map = TerrainMap::new();
    SceneFrame {
        id,
        time,
        eagle_broken: false,
        map: Some(MapFrame::from_terrain(&map)),
        terrain: None,
        tanks: vec![TankFrame {
            id: 1,
            side: TankSide::Player,
            level: TankLevel::Basic,
            color: TankColor::Yellow,
            direction: Direction::Right,
            x: 32.0,
            y: 48.0,
            moving: true,
            visible: true,
            helmet: true,
            with_power_up: false,
            hp: 1,
            born_at: 0.0,
        }],
        bullets: vec![BulletFrame {
            id: 2,
            x: 64.0,
            y: 80.0,
        }],
        explosions: vec![
            ExplosionFrame {
                id: 3,
                cx: 100.0,
                cy: 120.0,
                shape: ExplosionShape::Small0,
            },
            ExplosionFrame {
                id: 4,
                cx: 100.0,
                cy: 120.0,
                shape: ExplosionShape::Big1,
            },
        ],
        power_ups: vec![PowerUpFrame {
            id: 5,
            name: PowerUpName::Star,
            x: 16.0,
            y: 32.0,
            visible: false,
        }],
        flickers: vec![
            FlickerFrame {
                id: 6,
                x: 48.0,
                y: 64.0,
                shape: FlickerShape::Two,
            },
            FlickerFrame {
                id: 7,
                x: 80.0,
                y: 96.0,
                shape: FlickerShape::Zero,
            },
        ],
        score_popups: vec![
            ScorePopupFrame {
                id: 8,
                score: 300,
                x: 10.0,
                y: 20.0,
                visible: true,
            },
            ScorePopupFrame {
                id: 9,
                score: 500,
                x: 30.0,
                y: 40.0,
                visible: false,
            },
        ],
    }
}

#[test]
fn test_round_trip_lan_view_payloads() {
    let hud = HudView {
        hud_visible: true,
        remaining_bots: 7,
        lives: vec![2, 1],
        autopilot: vec![false, false],
        can_borrow_life: vec![true, false],
        curtain: 0.5,
        stage_name: String::from("1"),
        gameover_progress: Some(0.25),
        awaiting_key: false,
    };
    let hud_text = hud_view_to_ron(&hud).expect("HUD encodes");
    assert_eq!(hud_view_from_ron(&hud_text).expect("HUD decodes"), hud);
    assert!(hud_view_from_ron("not ron").is_err());

    let statistics = StatisticsView {
        stage_name: String::from("1"),
        hi_score: 20000,
        scores: vec![100, 200],
        counts: vec![[1, 2, 3, 4], [-1, -1, -1, -1]],
        autopilot: vec![false, false],
        show_total: false,
    };
    let statistics_text = statistics_view_to_ron(&statistics).expect("statistics encodes");
    assert_eq!(
        statistics_view_from_ron(&statistics_text).expect("statistics decodes"),
        statistics
    );
    assert!(statistics_view_from_ron("not ron").is_err());
}

#[test]
fn test_rebuild_every_explosion_and_flicker_shape() {
    for shape in [
        ExplosionShape::Small0,
        ExplosionShape::Small1,
        ExplosionShape::Small2,
        ExplosionShape::Big0,
        ExplosionShape::Big1,
    ] {
        let frame = ExplosionFrame {
            id: 11,
            cx: 100.0,
            cy: 120.0,
            shape,
        };
        let explosion = explosion_from_frame(&frame);
        assert_eq!(explosion.id, 11);
        assert_eq!(explosion.cx, 100.0);
        assert_eq!(explosion.cy, 120.0);
        assert_eq!(explosion.shape(), shape);
        assert!(!explosion.done);
        let expected_kind = match shape {
            ExplosionShape::Big0 | ExplosionShape::Big1 => ExplosionKind::Big,
            _ => ExplosionKind::Small,
        };
        assert_eq!(explosion.kind, expected_kind);
    }

    for shape in [
        FlickerShape::Zero,
        FlickerShape::One,
        FlickerShape::Two,
        FlickerShape::Three,
    ] {
        let frame = FlickerFrame {
            id: 12,
            x: 48.0,
            y: 64.0,
            shape,
        };
        let flicker = flicker_from_frame(&frame);
        assert_eq!(flicker.id, 12);
        assert_eq!(flicker.x(), 48.0);
        assert_eq!(flicker.y(), 64.0);
        assert_eq!(flicker.shape(), shape);
        assert!(!flicker.done);
    }
}

#[test]
fn test_map_lan_pause_overlays_by_role() {
    let host = lan_pause_overlay(Role::Host, Some(Role::Host), PLAYER_1_CONTROLS);
    let menu = host.menu.as_ref().expect("host menu");
    assert_eq!(menu.items, vec!["resume", "leave room"]);
    assert_eq!(menu.index, 0);
    assert_eq!(menu.legend.len(), 1);
    assert!(menu.legend[0].starts_with("Ⅰ move"));
    assert!(host.notice.is_none());

    let host_paused_notice = lan_pause_overlay(Role::Guest, Some(Role::Host), PLAYER_1_CONTROLS);
    assert!(host_paused_notice.menu.is_none());
    assert_eq!(host_paused_notice.notice.as_deref(), Some("Ⅰp paused"));

    let guest = lan_pause_overlay(Role::Guest, Some(Role::Guest), PLAYER_1_CONTROLS);
    let menu = guest.menu.as_ref().expect("guest menu");
    assert!(menu.legend[0].starts_with("Ⅱ move"));

    let guest_paused_notice = lan_pause_overlay(Role::Host, Some(Role::Guest), PLAYER_1_CONTROLS);
    assert_eq!(guest_paused_notice.notice.as_deref(), Some("Ⅱp paused"));

    let running = lan_pause_overlay(Role::Host, None, PLAYER_1_CONTROLS);
    assert!(running.menu.is_none());
    assert!(running.notice.is_none());

    let shifted = lan_pause_overlay_at(Role::Host, Some(Role::Host), PLAYER_1_CONTROLS, 1);
    assert_eq!(shifted.menu.as_ref().expect("shifted menu").index, 1);
    let clamped = lan_pause_overlay_at(Role::Host, Some(Role::Host), PLAYER_1_CONTROLS, 9);
    assert_eq!(clamped.menu.as_ref().expect("clamped menu").index, 1);
}

#[test]
fn test_host_present_and_broadcast_flow() {
    let mut runtime = HostBattleRuntime::new(stages(), "1", PLAYER_1_CONTROLS, 42);
    let mut stage = StageView::default();
    let mut hud = HudView::default();
    let mut statistics = StatisticsOverlay::default();
    let mut pause = PauseOverlay::default();

    let first = runtime.present(&mut stage, &mut hud, &mut statistics, &mut pause, 20000);
    let frame = first.frame.expect("initial frame");
    assert!(frame.scene.is_none());
    let sent_hud =
        hud_view_from_ron(frame.view.as_deref().expect("view payload")).expect("view decodes");
    assert_eq!(sent_hud, hud);
    assert!(first.result.is_none());

    assert!(runtime.apply_key(PhysicalKey::KeyW, true));
    assert!(runtime
        .battle()
        .input()
        .manager()
        .is_down(PLAYER_1_CONTROLS.up));
    assert!(!runtime.apply_key(PhysicalKey::Escape, true));

    let mut audio = SilentAudio;
    for _ in 0..60 {
        runtime.step(&mut audio);
    }
    assert_eq!(runtime.battle().input().ticks(), 60);

    let second = runtime.present(&mut stage, &mut hud, &mut statistics, &mut pause, 20000);
    let frame = second.frame.expect("scene frame");
    let scene = frame.scene.expect("scene snapshot");
    assert!(scene.map.is_some());
    assert!(frame.sounds.contains(&SoundName::StageStart));
    assert_eq!(stage.generation, 1);
    assert!(stage.snapshot.is_some());
    assert_eq!(hud.stage_name, "1");
    assert_eq!(hud.lives.len(), 2);
    let sent_hud =
        hud_view_from_ron(frame.view.as_deref().expect("view payload")).expect("view decodes");
    assert_eq!(sent_hud, hud);

    let third = runtime.present(&mut stage, &mut hud, &mut statistics, &mut pause, 20000);
    assert!(third.frame.is_none());
}

#[test]
fn test_host_pause_peer_and_result() {
    let mut runtime = HostBattleRuntime::new(stages(), "1", PLAYER_1_CONTROLS, 7);
    let mut stage = StageView::default();
    let mut hud = HudView::default();
    let mut statistics = StatisticsOverlay::default();
    let mut pause = PauseOverlay::default();
    runtime.present(&mut stage, &mut hud, &mut statistics, &mut pause, 20000);

    let paused = runtime
        .handle_peer(&PeerWire::pause(true))
        .expect("pause notification");
    assert_eq!(paused, PeerWire::paused(Some(Role::Guest)));
    runtime.present(&mut stage, &mut hud, &mut statistics, &mut pause, 20000);
    assert!(pause.menu.is_none());
    assert_eq!(pause.notice.as_deref(), Some("Ⅱp paused"));

    let resumed = runtime
        .handle_peer(&PeerWire::pause(false))
        .expect("resume notification");
    assert_eq!(resumed, PeerWire::paused(None));
    runtime.present(&mut stage, &mut hud, &mut statistics, &mut pause, 20000);
    assert_eq!(pause, PauseOverlay::default());

    assert_eq!(
        runtime.toggle_pause(),
        Some(PeerWire::paused(Some(Role::Host)))
    );
    runtime.present(&mut stage, &mut hud, &mut statistics, &mut pause, 20000);
    let menu = pause.menu.as_ref().expect("host menu");
    assert_eq!(menu.items, vec!["resume", "leave room"]);
    assert_eq!(menu.index, 0);
    assert!(menu.legend[0].starts_with("Ⅰ move"));
    assert!(pause.notice.is_none());

    assert_eq!(runtime.pause_key(MenuKey::Down), None);
    assert_eq!(runtime.pause_key(MenuKey::Left), None);
    assert_eq!(runtime.pause_key(MenuKey::Right), None);
    assert_eq!(runtime.pause_key(MenuKey::Back), None);
    runtime.present(&mut stage, &mut hud, &mut statistics, &mut pause, 20000);
    assert_eq!(pause.menu.as_ref().expect("host menu").index, 1);
    assert_eq!(
        runtime.pause_key(MenuKey::Confirm),
        Some(LanPauseItem::LeaveRoom)
    );
    assert_eq!(runtime.pause_key(MenuKey::Up), None);
    assert_eq!(
        runtime.pause_key(MenuKey::Confirm),
        Some(LanPauseItem::Resume)
    );
    assert_eq!(runtime.pause_key(MenuKey::Up), None);
    assert_eq!(
        runtime.pause_key(MenuKey::Confirm),
        Some(LanPauseItem::LeaveRoom)
    );
    runtime.pause_hover(0);
    runtime.pause_hover(5);
    runtime.present(&mut stage, &mut hud, &mut statistics, &mut pause, 20000);
    assert_eq!(pause.menu.as_ref().expect("host menu").index, 0);

    assert_eq!(
        runtime.request_pause(PauseRequest::MenuResume),
        Some(PeerWire::paused(None))
    );
    assert_eq!(runtime.pause_key(MenuKey::Confirm), None);
    assert_eq!(
        runtime.background_pause(),
        Some(PeerWire::paused(Some(Role::Host)))
    );
    runtime.present(&mut stage, &mut hud, &mut statistics, &mut pause, 20000);
    assert_eq!(pause.menu.as_ref().expect("reopened host menu").index, 0);
    assert_eq!(
        runtime.request_pause(PauseRequest::MenuResume),
        Some(PeerWire::paused(None))
    );
    runtime
        .battle_mut()
        .session_mut()
        .enter_phase(SessionPhase::Ended);
    let ended = runtime.present(&mut stage, &mut hud, &mut statistics, &mut pause, 20000);
    let result = ended.result.expect("end result");
    assert_eq!(result.stage_name, "1");
    assert_eq!(result.scores.len(), 2);
    assert!(!result.cleared);
    assert!(runtime
        .present(&mut stage, &mut hud, &mut statistics, &mut pause, 20000)
        .result
        .is_none());
    assert_eq!(runtime.request_pause(PauseRequest::Toggle), None);
    assert!(pause.menu.is_none());
    assert!(pause.notice.is_none());
}

#[test]
fn test_broadcast_stage_change_to_guest() {
    let mut host = HostBattleRuntime::new(stages(), "1", PLAYER_1_CONTROLS, 3);
    let mut host_stage = StageView::default();
    let mut hud = HudView::default();
    let mut statistics = StatisticsOverlay::default();
    let mut pause = PauseOverlay::default();
    let mut guest = GuestBattleRuntime::new(PLAYER_1_CONTROLS);
    let mut mirror = FrameMirror::default();
    let mut guest_stage = StageView::default();
    let mut guest_hud = HudView::default();
    let mut guest_statistics = StatisticsOverlay::default();
    let mut guest_pause = PauseOverlay::default();
    let mut audio = SilentAudio;

    host.present(&mut host_stage, &mut hud, &mut statistics, &mut pause, 0);
    for _ in 0..60 {
        host.step(&mut audio);
    }
    let frame = host
        .present(&mut host_stage, &mut hud, &mut statistics, &mut pause, 0)
        .frame
        .expect("stage 1 frame");
    assert_eq!(frame.scene.as_ref().expect("scene").id, 1);
    mirror.apply(&frame);
    guest.present(
        &mut mirror,
        &mut guest_stage,
        &mut guest_hud,
        &mut guest_statistics,
        &mut guest_pause,
        true,
    );
    assert_eq!(host_stage.generation, 1);
    assert_eq!(guest_stage.generation, 1);

    host.battle_mut().session_mut().stage_index = 1;
    host.battle_mut()
        .session_mut()
        .enter_phase(SessionPhase::Enter);
    for _ in 0..60 {
        host.step(&mut audio);
    }
    let frame = host
        .present(&mut host_stage, &mut hud, &mut statistics, &mut pause, 0)
        .frame
        .expect("stage 2 frame");
    let scene = frame.scene.as_ref().expect("scene");
    assert_eq!(scene.id, 2);
    assert!(scene.map.is_some());
    mirror.apply(&frame);
    guest.present(
        &mut mirror,
        &mut guest_stage,
        &mut guest_hud,
        &mut guest_statistics,
        &mut guest_pause,
        true,
    );
    assert_eq!(host_stage.generation, 2);
    assert_eq!(guest_stage.generation, 2);
    assert_eq!(guest_hud.stage_name, "2");
    let host_map = &host_stage.snapshot.as_ref().expect("host snapshot").map;
    let guest_map = &guest_stage.snapshot.as_ref().expect("guest snapshot").map;
    assert_eq!(guest_map.brick_cells(), host_map.brick_cells());
    assert_eq!(guest_map.eagle(), host_map.eagle());
}

#[test]
fn test_guest_input_loop_and_pause_requests() {
    let mut guest = GuestBattleRuntime::new(PLAYER_1_CONTROLS);
    assert!(!guest.input_running());
    guest.start(0.0);
    assert!(guest.input_running());
    assert!(guest.apply_key(PhysicalKey::KeyW, true));
    assert!(!guest.apply_key(PhysicalKey::Escape, true));

    let expected = PeerWire::input(encode_input(&bc_lan::InputSample {
        direction: Some(Direction::Up),
        fire_held: false,
        fire_pressed: false,
    }));
    assert_eq!(guest.advance_input(STEP_MS), vec![expected.clone()]);
    assert_eq!(guest.advance_input(STEP_MS * 2.0), vec![expected]);

    assert!(guest.handle_peer(&PeerWire::paused(Some(Role::Host))));
    assert_eq!(guest.paused_by(), Some(Role::Host));
    assert!(guest.paused());
    assert!(!guest.input.is_down(PLAYER_1_CONTROLS.up));
    assert_eq!(guest.pause_key(MenuKey::Confirm), None);
    assert_eq!(guest.toggle_pause(), PeerWire::pause(false));
    assert_eq!(guest.background_pause(), PeerWire::pause(true));
    assert!(guest.advance_input(STEP_MS * 5.0).is_empty());

    assert!(guest.apply_key(PhysicalKey::KeyW, false));
    assert!(guest.apply_key(PhysicalKey::KeyW, true));
    assert!(guest.input.is_down(PLAYER_1_CONTROLS.up));
    assert!(guest.handle_peer(&PeerWire::paused(Some(Role::Host))));
    assert!(!guest.input.is_down(PLAYER_1_CONTROLS.up));

    assert!(guest.handle_peer(&PeerWire::paused(None)));
    assert!(!guest.paused());
    assert_eq!(guest.toggle_pause(), PeerWire::pause(true));
    assert!(!guest.handle_peer(&PeerWire::input(0)));

    guest.stop();
    assert!(!guest.input_running());
    assert!(guest.advance_input(STEP_MS * 8.0).is_empty());
}

#[test]
fn test_guest_owns_pause_menu_keys() {
    let mut guest = GuestBattleRuntime::new(PLAYER_1_CONTROLS);

    assert!(guest.handle_peer(&PeerWire::paused(Some(Role::Guest))));
    assert_eq!(guest.pause_key(MenuKey::Down), None);
    let pause = guest.pause_overlay();
    assert_eq!(pause.menu.as_ref().expect("guest menu").index, 1);
    assert_eq!(
        guest.pause_key(MenuKey::Confirm),
        Some(LanPauseItem::LeaveRoom)
    );
    assert_eq!(guest.pause_key(MenuKey::Up), None);
    assert_eq!(
        guest.pause_key(MenuKey::Confirm),
        Some(LanPauseItem::Resume)
    );
    assert_eq!(guest.pause_key(MenuKey::Up), None);
    guest.pause_hover(1);
    let pause = guest.pause_overlay();
    assert_eq!(pause.menu.as_ref().expect("guest menu").index, 1);

    assert!(guest.handle_peer(&PeerWire::paused(None)));
    assert!(guest.pause_overlay().menu.is_none());
    assert_eq!(guest.pause_key(MenuKey::Confirm), None);

    assert!(guest.handle_peer(&PeerWire::paused(Some(Role::Guest))));
    let pause = guest.pause_overlay();
    assert_eq!(pause.menu.as_ref().expect("reopened guest menu").index, 0);
}

#[test]
fn test_guest_present_reconstructs_mirror_scene_and_views() {
    let mut guest = GuestBattleRuntime::new(PLAYER_1_CONTROLS);
    let mut mirror = FrameMirror::default();
    let mut stage = StageView::default();
    let mut hud = HudView::default();
    let mut statistics = StatisticsOverlay::default();
    let mut pause = PauseOverlay::default();

    let host_hud = HudView {
        hud_visible: true,
        remaining_bots: 4,
        lives: vec![3, 2],
        autopilot: vec![false, false],
        can_borrow_life: vec![true, true],
        curtain: 0.25,
        stage_name: String::from("1"),
        gameover_progress: None,
        awaiting_key: false,
    };
    let host_statistics = StatisticsView {
        stage_name: String::from("1"),
        hi_score: 20000,
        scores: vec![100, 200],
        counts: vec![[1, 2, 3, 4], [-1, -1, -1, -1]],
        autopilot: vec![false, false],
        show_total: false,
    };
    mirror.apply(&FrameMessage {
        scene: Some(sample_scene(1, 1200.0)),
        view: Some(hud_view_to_ron(&host_hud).expect("HUD encodes")),
        statistics: Some(Some(
            statistics_view_to_ron(&host_statistics).expect("statistics encodes"),
        )),
        sounds: vec![SoundName::BulletShot, SoundName::Explosion1],
    });

    let before = guest.present(
        &mut mirror,
        &mut stage,
        &mut hud,
        &mut statistics,
        &mut pause,
        false,
    );
    assert!(!before.scene_rendered);
    assert_eq!(
        before.sounds,
        vec![SoundName::BulletShot, SoundName::Explosion1]
    );
    assert!(stage.snapshot.is_none());
    assert_eq!(hud, host_hud);
    assert_eq!(statistics.view, Some(host_statistics.clone()));

    let ready = guest.present(
        &mut mirror,
        &mut stage,
        &mut hud,
        &mut statistics,
        &mut pause,
        true,
    );
    assert!(ready.scene_rendered);
    assert!(ready.sounds.is_empty());
    assert_eq!(stage.generation, 1);
    let snapshot = stage.snapshot.as_ref().expect("stage snapshot");
    assert_eq!(snapshot.time, 1200.0);
    assert!(snapshot.map.eagle().is_none());
    assert_eq!(snapshot.tanks.len(), 1);
    assert_eq!(snapshot.tanks[0].id, 1);
    assert_eq!(snapshot.tanks[0].direction, Direction::Right);
    assert_eq!(snapshot.tanks[0].helmet_duration, 1.0);
    assert_eq!(snapshot.bullets.len(), 1);
    assert_eq!(snapshot.bullets[0].x, 64.0);
    assert_eq!(snapshot.explosions.len(), 2);
    assert_eq!(snapshot.explosions[0].shape(), ExplosionShape::Small0);
    assert_eq!(snapshot.explosions[1].shape(), ExplosionShape::Big1);
    assert_eq!(snapshot.power_ups.len(), 1);
    assert!(!snapshot.power_ups[0].visible);
    assert_eq!(snapshot.flickers.len(), 2);
    assert_eq!(snapshot.flickers[0].shape(), FlickerShape::Two);
    assert_eq!(snapshot.flickers[1].shape(), FlickerShape::Zero);
    assert_eq!(snapshot.score_popups.len(), 2);
    assert!(snapshot.score_popups[0].visible());
    assert!(!snapshot.score_popups[1].visible());

    assert!(guest.handle_peer(&PeerWire::paused(Some(Role::Host))));
    let paused = guest.present(
        &mut mirror,
        &mut stage,
        &mut hud,
        &mut statistics,
        &mut pause,
        true,
    );
    assert!(!paused.scene_rendered);
    assert!(paused.sounds.is_empty());
    assert!(pause.menu.is_none());
    assert_eq!(pause.notice.as_deref(), Some("Ⅰp paused"));

    let updated_hud = HudView {
        stage_name: String::from("2"),
        ..host_hud.clone()
    };
    mirror.apply(&FrameMessage {
        scene: None,
        view: Some(hud_view_to_ron(&updated_hud).expect("HUD encodes")),
        statistics: Some(None),
        sounds: Vec::new(),
    });
    let update = guest.present(
        &mut mirror,
        &mut stage,
        &mut hud,
        &mut statistics,
        &mut pause,
        true,
    );
    assert!(update.scene_rendered);
    assert_eq!(stage.generation, 1);
    assert_eq!(hud, updated_hud);
    assert_eq!(statistics.view, None);

    mirror.apply(&FrameMessage {
        scene: Some(sample_scene(2, 50.0)),
        view: None,
        statistics: None,
        sounds: Vec::new(),
    });
    guest.present(
        &mut mirror,
        &mut stage,
        &mut hud,
        &mut statistics,
        &mut pause,
        true,
    );
    assert_eq!(stage.generation, 2);
}
