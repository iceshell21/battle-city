use super::*;
use bc_core::map::{parse_stage, StageRegistry};

fn raw_stage() -> RawStageConfig {
    let mut rows: Vec<Vec<&str>> = vec![vec!["x"; 13]; 13];
    rows[0][0] = "b1";
    rows[0][2] = "t1";
    rows[1][0] = "r";
    rows[2][0] = "f";
    rows[3][0] = "s";
    rows[12][12] = "e";
    RawStageConfig {
        name: String::from("Stage A"),
        custom: false,
        difficulty: 2,
        map: rows.iter().map(|row| row.join(" ")).collect(),
        bots: vec![String::from("10*basic"), String::from("4*fast")],
    }
}

#[test]
fn test_empty_editor_stage() {
    let stage = empty_editor_stage();
    assert_eq!(stage.name, "");
    assert_eq!(stage.difficulty, 1);
    assert_eq!(stage.items.len(), 169);
    assert!(stage.items.iter().all(|item| *item == MapItem::EMPTY));
    assert_eq!(stage.bots, default_bots());
    assert_eq!(stage.total_bots(), 20);
    assert!(!stage.has_eagle());
}

#[test]
fn test_raw_to_editor_rebuilds_blocks() {
    let editor = raw_to_editor(&raw_stage()).expect("editor stage");
    assert_eq!(editor.name, "Stage A");
    assert_eq!(editor.difficulty, 2);
    assert_eq!(
        editor.items[0],
        MapItem {
            kind: MapItemType::Brick,
            hex: 0b0001
        }
    );
    assert_eq!(
        editor.items[2],
        MapItem {
            kind: MapItemType::Steel,
            hex: 0b0001
        }
    );
    assert_eq!(editor.items[13].kind, MapItemType::River);
    assert_eq!(editor.items[26].kind, MapItemType::Forest);
    assert_eq!(editor.items[39].kind, MapItemType::Snow);
    assert_eq!(editor.items[168].kind, MapItemType::Eagle);
    assert_eq!(
        editor.bots[0],
        BotGroupConfig {
            tank_level: TankLevel::Basic,
            count: 10
        }
    );
    assert_eq!(
        editor.bots[1],
        BotGroupConfig {
            tank_level: TankLevel::Fast,
            count: 4
        }
    );
    assert_eq!(editor.bots[2].count, 0);
    assert_eq!(editor.bots[2].tank_level, TankLevel::Basic);
}

#[test]
fn test_raw_to_editor_rejects_more_than_four_groups() {
    let mut raw = raw_stage();
    raw.bots = vec![
        String::from("1*basic"),
        String::from("1*basic"),
        String::from("1*basic"),
        String::from("1*basic"),
        String::from("1*basic"),
    ];
    assert!(matches!(
        raw_to_editor(&raw),
        Err(EditorError::TooManyBotGroups)
    ));
}

#[test]
fn test_raw_to_editor_rejects_invalid_map() {
    let mut raw = raw_stage();
    raw.map[0] = String::from("q1");
    assert!(matches!(raw_to_editor(&raw), Err(EditorError::Load(_))));
}

#[test]
fn test_editor_round_trip() {
    let mut stage = empty_editor_stage();
    stage.name = String::from("round");
    stage.items[0] = MapItem {
        kind: MapItemType::Brick,
        hex: 0b0101,
    };
    stage.items[1] = MapItem {
        kind: MapItemType::Steel,
        hex: 0b1010,
    };
    stage.items[2] = MapItem {
        kind: MapItemType::Eagle,
        hex: 0xf,
    };
    stage.items[3] = MapItem {
        kind: MapItemType::River,
        hex: 0xf,
    };
    stage.bots[0].count = 3;
    let raw = editor_to_raw(&stage);
    let back = raw_to_editor(&raw).expect("round trip");
    assert_eq!(back.name, "round");
    assert_eq!(back.items[0], stage.items[0]);
    assert_eq!(back.items[1], stage.items[1]);
    assert_eq!(back.items[2], stage.items[2]);
    assert_eq!(back.items[3], stage.items[3]);
    assert_eq!(back.bots, stage.bots);
}

#[test]
fn test_serialize_item() {
    assert_eq!(
        serialize_item(&MapItem {
            kind: MapItemType::Brick,
            hex: 0x5
        }),
        "B5"
    );
    assert_eq!(
        serialize_item(&MapItem {
            kind: MapItemType::Steel,
            hex: 0xa
        }),
        "Ta"
    );
    assert_eq!(
        serialize_item(&MapItem {
            kind: MapItemType::Brick,
            hex: 0
        }),
        "X"
    );
    assert_eq!(
        serialize_item(&MapItem {
            kind: MapItemType::Eagle,
            hex: 0xf
        }),
        "E"
    );
    assert_eq!(serialize_item(&MapItem::EMPTY), "X");
}

#[test]
fn test_editor_to_raw_rows_and_bots() {
    let mut stage = empty_editor_stage();
    stage.name = String::from("AbC");
    stage.bots[0].count = 0;
    stage.bots[1].count = 2;
    stage.bots[2].count = 0;
    stage.bots[3].count = 0;
    let raw = editor_to_raw(&stage);
    assert_eq!(raw.name, "abc");
    assert!(!raw.custom);
    assert_eq!(raw.map.len(), 13);
    assert!(raw.map.iter().all(|row| row.chars().count() == 39));
    assert_eq!(raw.bots, vec![String::from("2*fast")]);
}

#[test]
fn test_round_trips_builtin_stages_through_editor() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    assert_eq!(registry.len(), 35);
    for stage in registry.stages() {
        let editor = raw_to_editor(stage).expect("built-in opens in editor");
        let round_trip = editor_to_raw(&editor);
        let expected = parse_stage(stage).expect("original parses");
        let actual = parse_stage(&round_trip).expect("round-trip parses");
        assert_eq!(
            actual.difficulty, expected.difficulty,
            "stage {}",
            stage.name
        );
        assert_eq!(
            actual.terrain.eagle(),
            expected.terrain.eagle(),
            "stage {}",
            stage.name
        );
        for (label, actual_cells, expected_cells) in [
            (
                "bricks",
                actual.terrain.brick_cells(),
                expected.terrain.brick_cells(),
            ),
            (
                "steels",
                actual.terrain.steel_cells(),
                expected.terrain.steel_cells(),
            ),
            (
                "rivers",
                actual.terrain.river_cells(),
                expected.terrain.river_cells(),
            ),
            (
                "snows",
                actual.terrain.snow_cells(),
                expected.terrain.snow_cells(),
            ),
            (
                "forests",
                actual.terrain.forest_cells(),
                expected.terrain.forest_cells(),
            ),
        ] {
            assert_eq!(actual_cells, expected_cells, "stage {} {label}", stage.name);
        }
        assert_eq!(actual.bots, expected.bots, "stage {}", stage.name);
    }
}

#[test]
fn test_serializes_editor_stage_format() {
    let mut stage = empty_editor_stage();
    stage.name = String::from("My-1");
    stage.items[0] = MapItem {
        kind: MapItemType::Brick,
        hex: 0b0101,
    };
    stage.items[1] = MapItem {
        kind: MapItemType::Steel,
        hex: 0xf,
    };
    stage.items[2] = MapItem {
        kind: MapItemType::Brick,
        hex: 0,
    };
    stage.items[12 * 13 + 6] = MapItem {
        kind: MapItemType::Eagle,
        hex: 0xf,
    };
    let raw = editor_to_raw(&stage);
    assert_eq!(raw.name, "my-1");
    assert_eq!(
        raw.map[0].split_whitespace().take(3).collect::<Vec<_>>(),
        vec!["B5", "Tf", "X"]
    );
    assert_eq!(raw.map[12].split_whitespace().nth(6), Some("E"));
    assert_eq!(
        raw.bots,
        vec![
            String::from("10*basic"),
            String::from("4*fast"),
            String::from("4*power"),
            String::from("2*armor"),
        ]
    );
    let back = raw_to_editor(&raw).expect("raw converts back");
    assert_eq!(
        back.items[0],
        MapItem {
            kind: MapItemType::Brick,
            hex: 0b0101,
        }
    );
}

#[test]
fn test_pads_missing_bot_groups_with_zeros() {
    let mut raw = editor_to_raw(&empty_editor_stage());
    raw.bots = vec![String::from("20*fast")];
    let editor = raw_to_editor(&raw).expect("raw converts");
    assert_eq!(
        editor.bots,
        vec![
            BotGroupConfig {
                tank_level: TankLevel::Fast,
                count: 20,
            },
            BotGroupConfig {
                tank_level: TankLevel::Basic,
                count: 0,
            },
            BotGroupConfig {
                tank_level: TankLevel::Basic,
                count: 0,
            },
            BotGroupConfig {
                tank_level: TankLevel::Basic,
                count: 0,
            },
        ]
    );
}

#[test]
fn test_rejects_editing_more_than_four_bot_groups() {
    let mut raw = editor_to_raw(&empty_editor_stage());
    raw.bots = vec![
        String::from("4*basic"),
        String::from("4*fast"),
        String::from("4*power"),
        String::from("4*armor"),
        String::from("4*basic"),
    ];
    assert!(matches!(
        raw_to_editor(&raw),
        Err(EditorError::TooManyBotGroups)
    ));
}

#[test]
fn test_tank_level_names() {
    for level in TankLevel::ALL {
        assert_eq!(tank_level_from_name(tank_level_name(level)), Some(level));
    }
    assert_eq!(tank_level_from_name("unknown"), None);
}

#[test]
fn test_item_letters() {
    let letters: String = [
        MapItemType::Empty,
        MapItemType::Eagle,
        MapItemType::Brick,
        MapItemType::Steel,
        MapItemType::River,
        MapItemType::Snow,
        MapItemType::Forest,
    ]
    .into_iter()
    .map(item_letter)
    .collect();
    assert_eq!(letters, "XEBTRSF");
}
