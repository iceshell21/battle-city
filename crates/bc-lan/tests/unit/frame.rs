use super::*;
use bc_core::map::TerrainMap;
use bc_core::scene::BattleScene;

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
