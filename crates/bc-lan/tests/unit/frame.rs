use super::*;
use bc_core::constants::{PLAYER1_SPAWN, PLAYER2_SPAWN};
use bc_core::map::{parse_stage, ParsedStage, StageRegistry, TerrainMap};
use bc_core::rng::SeededRng;
use bc_core::scene::BattleScene;
use bc_core::session::{GameSession, PlayerConfig, SessionOptions};
use bc_core::systems::input::{InputManager, KeyCode, PlayerControls};
use bc_core::types::AudioPort;

use crate::battle::STEP_MS;
use crate::client::PeerWire;
use crate::input::{HostInput, InputSample, REMOTE_CONTROL};

fn scene() -> BattleScene {
    BattleScene::new(TerrainMap::new(), Vec::new(), 0, 1)
}

fn base_frame(id: u32, time: f64) -> SceneFrame {
    SceneFrame {
        id,
        time,
        eagle_broken: false,
        map: None,
        terrain: None,
        tanks: Vec::new(),
        bullets: Vec::new(),
        explosions: Vec::new(),
        power_ups: Vec::new(),
        flickers: Vec::new(),
        score_popups: Vec::new(),
    }
}

#[test]
fn test_pack_unpack() {
    let cells = vec![true, false, true, true, false, false, false, false, true];
    let packed = pack_bits(&cells);
    assert_eq!(packed, "d01");
    let mut into = vec![false; cells.len()];
    unpack_bits(&packed, &mut into);
    assert_eq!(into, cells);
}

#[test]
fn test_unpack_missing_digits() {
    let mut into = vec![false; 12];
    unpack_bits("f", &mut into);
    assert_eq!(into[0..4], [true; 4]);
    assert!(into[4..].iter().all(|cell| !cell));
}

#[test]
fn test_packs_and_unpacks_any_length() {
    let mut rng = SeededRng::new(7);
    for n in [2704usize, 676, 169, 1, 5] {
        let cells: Vec<bool> = (0..n).map(|_| rng.next_f64() < 0.4).collect();
        let hex = pack_bits(&cells);
        assert_eq!(hex.len(), n.div_ceil(4));
        let mut into = vec![true; n];
        unpack_bits(&hex, &mut into);
        assert_eq!(into, cells);
    }
}

#[test]
fn test_rounding() {
    assert_eq!(round_position(1.2345), 1.23);
    assert_eq!(round_position(10.0), 10.0);
    assert_eq!(round_position(0.005), 0.01);
}

#[test]
fn test_tank_round_trip() {
    let mut tank = Tank::new(7, TankSide::Bot, 32.126, 48.987);
    tank.level = TankLevel::Armor;
    tank.color = TankColor::Red;
    tank.direction = Direction::Left;
    tank.moving = true;
    tank.visible = false;
    tank.helmet_duration = 100.0;
    tank.with_power_up = true;
    tank.hp = 3;
    tank.born_at = 123.4;
    let frame = TankFrame::from_tank(&tank);
    assert_eq!(frame.x, 32.13);
    assert_eq!(frame.y, 48.99);
    assert_eq!(frame.born_at, 123.0);
    assert!(frame.helmet);
    let back = frame.to_tank();
    assert_eq!(back.id, 7);
    assert_eq!(back.side, TankSide::Bot);
    assert_eq!(back.level, TankLevel::Armor);
    assert_eq!(back.helmet_duration, 1.0);
    assert!(back.alive);
    assert_eq!(back.hp, 3);
}

#[test]
fn test_encoder_full_map_once() {
    let scene = scene();
    let mut encoder = SceneEncoder::new();
    let first = encoder.encode(Some(&scene)).expect("frame");
    assert_eq!(first.id, 1);
    assert!(first.map.is_some());
    assert!(first.terrain.is_none());
    let second = encoder.encode(Some(&scene)).expect("frame");
    assert_eq!(second.id, 1);
    assert!(second.map.is_none());
    assert!(second.terrain.is_none());
}

#[test]
fn test_encoder_terrain_delta() {
    let mut scene = scene();
    let mut encoder = SceneEncoder::new();
    encoder.encode(Some(&scene));
    let mut bricks = vec![false; N_BRICK * N_BRICK];
    bricks[0] = true;
    scene.world.terrain.apply_dynamic_terrain(&bricks, &[]);
    let frame = encoder.encode(Some(&scene)).expect("frame");
    assert!(frame.map.is_none());
    let delta = frame.terrain.expect("delta");
    assert_eq!(delta.bricks.chars().next(), Some('1'));
    assert!(encoder
        .encode(Some(&scene))
        .expect("frame")
        .terrain
        .is_none());
}

#[test]
fn test_encoder_null_keeps_state() {
    let scene = scene();
    let mut encoder = SceneEncoder::new();
    let first = encoder.encode(Some(&scene)).expect("frame");
    assert_eq!(encoder.encode(None), None);
    let second = encoder.encode(Some(&scene)).expect("frame");
    assert_eq!(second.id, first.id);
    assert!(second.map.is_none());
}

#[test]
fn test_encoder_new_scene_increments_id() {
    let first_scene = scene();
    let second_scene = scene();
    let mut encoder = SceneEncoder::new();
    assert_eq!(encoder.encode(Some(&first_scene)).expect("frame").id, 1);
    assert_eq!(encoder.encode(Some(&second_scene)).expect("frame").id, 2);
}

#[test]
fn test_detect_new_scene_stage_in_same_storage() {
    let mut slot = Some(scene());
    let mut encoder = SceneEncoder::new();
    let first = encoder.encode(slot.as_ref()).expect("frame");
    assert_eq!(first.id, 1);
    assert!(first.map.is_some());
    slot.as_mut().expect("scene").stage_number = 2;
    let second = encoder.encode(slot.as_ref()).expect("frame");
    assert_eq!(second.id, 2);
    assert!(second.map.is_some());
}

#[test]
fn test_mirror_gating() {
    let mut mirror = SceneMirror::default();
    mirror.apply(Some(&base_frame(1, 5.0)));
    assert!(mirror.map.is_none());
    assert_eq!(mirror.time, 0.0);

    let mut full = base_frame(1, 10.0);
    full.map = Some(MapFrame::from_terrain(&TerrainMap::new()));
    mirror.apply(Some(&full));
    assert!(mirror.map.is_some());
    assert_eq!(mirror.time, 10.0);
    assert_eq!(mirror.map.as_ref().expect("map").version(), 0);

    let mut mismatch = base_frame(2, 99.0);
    mismatch.map = None;
    mirror.apply(Some(&mismatch));
    assert_eq!(mirror.time, 10.0);

    let mut delta = base_frame(1, 12.0);
    let mut bricks = vec![false; N_BRICK * N_BRICK];
    bricks[0] = true;
    delta.terrain = Some(TerrainDelta {
        bricks: pack_bits(&bricks),
        steels: String::new(),
    });
    mirror.apply(Some(&delta));
    assert_eq!(mirror.time, 12.0);
    assert_eq!(mirror.map.as_ref().expect("map").version(), 1);
}

#[test]
fn test_mirror_applies_entities() {
    let mut mirror = SceneMirror::default();
    let mut full = base_frame(1, 10.0);
    full.map = Some(MapFrame::from_terrain(&TerrainMap::new()));
    full.eagle_broken = true;
    let tank = Tank::new(3, TankSide::Player, 0.0, 0.0);
    full.tanks.push(TankFrame::from_tank(&tank));
    mirror.apply(Some(&full));
    assert_eq!(mirror.tanks.len(), 1);
    assert!(mirror.eagle_broken);
    assert!(mirror.map.as_ref().expect("map").eagle_broken());
}

#[test]
fn test_frame_mirror_accumulates() {
    let mut mirror = FrameMirror::default();
    mirror.apply(&FrameMessage {
        scene: None,
        view: Some(String::from("v")),
        statistics: None,
        sounds: vec![SoundName::Pause],
    });
    assert_eq!(mirror.frames, 1);
    assert_eq!(mirror.view.as_deref(), Some("v"));
    assert_eq!(mirror.statistics, None);

    mirror.apply(&FrameMessage {
        statistics: Some(None),
        ..FrameMessage::default()
    });
    assert_eq!(mirror.statistics, None);

    mirror.apply(&FrameMessage {
        statistics: Some(Some(String::from("page"))),
        ..FrameMessage::default()
    });
    assert_eq!(mirror.statistics.as_deref(), Some("page"));

    for _ in 0..10 {
        mirror.apply(&FrameMessage {
            sounds: vec![SoundName::Pause, SoundName::BulletShot],
            ..FrameMessage::default()
        });
    }
    assert_eq!(mirror.sounds.len(), SOUND_BACKLOG);
}

struct SilentAudio;

impl AudioPort for SilentAudio {
    fn play(&mut self, _name: SoundName) {}
}

fn local_controls() -> PlayerControls {
    PlayerControls::new(
        KeyCode::new(1),
        KeyCode::new(2),
        KeyCode::new(3),
        KeyCode::new(4),
        KeyCode::new(5),
    )
}

struct PlayedRun {
    session: GameSession,
    mirror: FrameMirror,
    sizes: Vec<usize>,
    map_frames: usize,
    terrain_frames: usize,
}

fn play_and_mirror(ms: f64) -> PlayedRun {
    let local = local_controls();
    let registry = StageRegistry::builtin().expect("built-in stages");
    let stages: Vec<ParsedStage> = registry
        .stages()
        .iter()
        .map(|raw| parse_stage(raw).expect("parse stage"))
        .collect();
    let players = vec![
        PlayerConfig {
            control: local,
            color: TankColor::Yellow,
            spawn_pos: PLAYER1_SPAWN,
        },
        PlayerConfig {
            control: REMOTE_CONTROL,
            color: TankColor::Green,
            spawn_pos: PLAYER2_SPAWN,
        },
    ];
    let mut session = GameSession::new(
        stages,
        players,
        0,
        SessionOptions::new(false, SeededRng::new(3)),
    );
    let mut input = HostInput::new(&[local, REMOTE_CONTROL]);
    let mut encoder = SceneEncoder::new();
    let mut mirror = FrameMirror::default();
    let mut audio = SilentAudio;
    let mut sizes = Vec::new();
    let mut map_frames = 0;
    let mut terrain_frames = 0;
    let directions = [
        Direction::Up,
        Direction::Left,
        Direction::Up,
        Direction::Right,
    ];
    let frames = (ms / STEP_MS).round() as usize;
    for i in 0..frames {
        let direction = directions[(i / 40) % directions.len()];
        input.apply_remote(&InputSample {
            direction: Some(direction),
            fire_held: true,
            fire_pressed: i % 20 == 0,
        });
        input.manager_mut().key_down(local.fire);
        session.step(STEP_MS, input.manager(), &mut audio);
        input.end_tick();

        let scene = encoder.encode(session.scene.as_ref());
        if let Some(scene) = &scene {
            if scene.map.is_some() {
                map_frames += 1;
            }
            if scene.terrain.is_some() {
                terrain_frames += 1;
            }
        }
        let wire = PeerWire::frame(FrameMessage {
            scene,
            ..FrameMessage::default()
        });
        let encoded = wire.encode().expect("encode frame");
        sizes.push(encoded.len());
        let parsed = PeerWire::parse(&encoded).expect("parse frame");
        let message = parsed.frame_message().expect("frame message");
        mirror.apply(&message);
    }
    PlayedRun {
        session,
        mirror,
        sizes,
        map_frames,
        terrain_frames,
    }
}

#[test]
fn test_mirrors_twenty_second_two_player_run() {
    let run = play_and_mirror(20_000.0);
    assert_eq!(run.map_frames, 1);
    assert!(run.terrain_frames > 0);

    let scene = run.session.scene.as_ref().expect("scene");
    let mirrored = &run.mirror.scene;
    let host_map = &scene.world.terrain;
    let mirror_map = mirrored.map.as_ref().expect("mirror map");
    assert_eq!(mirror_map.brick_cells(), host_map.brick_cells());
    assert_eq!(mirror_map.steel_cells(), host_map.steel_cells());
    assert_eq!(mirror_map.river_cells(), host_map.river_cells());
    assert_eq!(mirror_map.snow_cells(), host_map.snow_cells());
    assert_eq!(mirror_map.forest_cells(), host_map.forest_cells());
    assert_eq!(mirror_map.eagle(), host_map.eagle());
    assert_eq!(mirror_map.eagle_broken(), host_map.eagle_broken());
    assert_eq!(mirrored.eagle_broken, host_map.eagle_broken());
    assert_eq!(mirrored.time, scene.time.round());

    let alive: Vec<_> = scene.world.tanks.iter().filter(|tank| tank.alive).collect();
    let host_tank_ids: Vec<u64> = alive.iter().map(|tank| tank.id).collect();
    let mirror_tank_ids: Vec<u64> = mirrored.tanks.iter().map(|tank| tank.id).collect();
    assert_eq!(mirror_tank_ids, host_tank_ids);
    for (mirror_tank, host_tank) in mirrored.tanks.iter().zip(alive.iter()) {
        assert_eq!(mirror_tank.side, host_tank.side);
        assert_eq!(mirror_tank.level, host_tank.level);
        assert_eq!(mirror_tank.color, host_tank.color);
        assert_eq!(mirror_tank.direction, host_tank.direction);
        assert_eq!(mirror_tank.hp, host_tank.hp);
        assert_eq!(mirror_tank.moving, host_tank.moving);
        assert_eq!(mirror_tank.visible, host_tank.visible);
        assert_eq!(mirror_tank.with_power_up, host_tank.with_power_up);
        assert_eq!(
            mirror_tank.helmet_duration() > 0.0,
            host_tank.helmet_duration > 0.0
        );
        assert!((mirror_tank.x - host_tank.x).abs() <= 0.005);
        assert!((mirror_tank.y - host_tank.y).abs() <= 0.005);
    }

    let host_bullet_ids: Vec<u64> = scene.world.bullets.iter().map(|bullet| bullet.id).collect();
    let mirror_bullet_ids: Vec<u64> = mirrored.bullets.iter().map(|bullet| bullet.id).collect();
    assert_eq!(mirror_bullet_ids, host_bullet_ids);

    let host_explosions: Vec<_> = scene
        .world
        .explosions
        .iter()
        .map(|explosion| (explosion.id, explosion.shape()))
        .collect();
    let mirror_explosions: Vec<_> = mirrored
        .explosions
        .iter()
        .map(|explosion| (explosion.id, explosion.shape))
        .collect();
    assert_eq!(mirror_explosions, host_explosions);

    let flickers = scene.flickers();
    let host_flickers: Vec<_> = flickers
        .iter()
        .map(|flicker| (flicker.id, flicker.shape()))
        .collect();
    let mirror_flickers: Vec<_> = mirrored
        .flickers
        .iter()
        .map(|flicker| (flicker.id, flicker.shape))
        .collect();
    assert_eq!(mirror_flickers, host_flickers);

    let host_power_ups: Vec<_> = scene
        .world
        .power_ups
        .iter()
        .map(|power_up| (power_up.id, power_up.name, power_up.visible))
        .collect();
    let mirror_power_ups: Vec<_> = mirrored
        .power_ups
        .iter()
        .map(|power_up| (power_up.id, power_up.name, power_up.visible))
        .collect();
    assert_eq!(mirror_power_ups, host_power_ups);

    let host_popups: Vec<_> = scene
        .world
        .score_popups
        .iter()
        .map(|popup| (popup.id, popup.score, popup.visible()))
        .collect();
    let mirror_popups: Vec<_> = mirrored
        .score_popups
        .iter()
        .map(|popup| (popup.id, popup.score, popup.visible))
        .collect();
    assert_eq!(mirror_popups, host_popups);
}

#[test]
fn test_keeps_playing_frame_size_budget() {
    const NATIVE_RON_MEDIAN_BUDGET: usize = 900;
    const NATIVE_RON_MAX_BUDGET: usize = 2000;

    let run = play_and_mirror(20_000.0);
    let mut playing: Vec<usize> = run.sizes.into_iter().filter(|size| *size > 40).collect();
    playing.sort_unstable();
    let median = playing[playing.len() / 2];
    let max = *playing.last().expect("playing frames");
    assert!(
        median < NATIVE_RON_MEDIAN_BUDGET,
        "native RON median frame size was {median}, budget {NATIVE_RON_MEDIAN_BUDGET}"
    );
    assert!(
        max < NATIVE_RON_MAX_BUDGET,
        "native RON max frame size was {max}, budget {NATIVE_RON_MAX_BUDGET}"
    );
}

#[test]
fn test_encoder_resends_map_when_scene_changes() {
    let local = local_controls();
    let input = InputManager::new(&[local]);
    let registry = StageRegistry::builtin().expect("built-in stages");
    let stages: Vec<ParsedStage> = registry
        .stages()
        .iter()
        .take(2)
        .map(|raw| parse_stage(raw).expect("parse stage"))
        .collect();
    let mut session = GameSession::new(
        stages,
        vec![PlayerConfig {
            control: local,
            color: TankColor::Yellow,
            spawn_pos: PLAYER1_SPAWN,
        }],
        0,
        SessionOptions::new(false, SeededRng::new(1)),
    );
    let mut audio = SilentAudio;
    let mut encoder = SceneEncoder::new();
    for _ in 0..200 {
        if session.scene.is_some() {
            break;
        }
        session.step(STEP_MS, &input, &mut audio);
    }
    assert!(session.scene.is_some(), "scene should load during enter");
    let first = encoder.encode(session.scene.as_ref()).expect("first frame");
    assert!(first.map.is_some());
    let second = encoder
        .encode(session.scene.as_ref())
        .expect("second frame");
    assert!(second.map.is_none());
    assert_eq!(second.id, first.id);

    let previous = session.scene.take();
    session.scene = Some(BattleScene::new(TerrainMap::new(), Vec::new(), 1, 2));
    let third = encoder.encode(session.scene.as_ref()).expect("next scene");
    assert_eq!(third.id, first.id + 1);
    assert!(third.map.is_some());
    drop(previous);
}

#[test]
fn test_frame_message_presence() {
    let message = FrameMessage {
        scene: None,
        view: None,
        statistics: None,
        sounds: Vec::new(),
    };
    let text = ron::ser::to_string(&message).expect("encode");
    assert!(!text.contains("view"));
    assert!(!text.contains("statistics"));
    assert!(!text.contains("sounds"));
    let parsed: FrameMessage = ron::from_str(&text).expect("decode");
    assert_eq!(parsed, message);

    let cleared = FrameMessage {
        statistics: Some(None),
        ..FrameMessage::default()
    };
    let text = ron::ser::to_string(&cleared).expect("encode");
    assert_eq!(
        ron::from_str::<FrameMessage>(&text).expect("decode"),
        cleared
    );
}
