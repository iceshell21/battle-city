use super::*;
use crate::constants::{N_BRICK, N_RIVER, N_STEEL};
use crate::map::stage::{parse_stage, parse_stage_bots, parse_stage_map};
use crate::types::{BotGroupConfig, Point, TankLevel};

/// One bot group of the expected roster: level and count.
type RosterGroup = (TankLevel, u32);

/// One expected stage: name, difficulty and ordered bot groups.
type RosterEntry = (&'static str, u8, &'static [RosterGroup]);

/// Lit sub-cells of one stage: bricks, steels, rivers, snows, forests.
type TerrainSummary = (usize, usize, usize, usize, usize);

/// Roster of the built-in stages: name, difficulty and ordered bot groups.
const EXPECTED_ROSTER: [RosterEntry; 35] = [
    ("1", 1, &[(TankLevel::Basic, 18), (TankLevel::Fast, 2)]),
    (
        "2",
        1,
        &[
            (TankLevel::Armor, 2),
            (TankLevel::Fast, 4),
            (TankLevel::Basic, 14),
        ],
    ),
    (
        "3",
        1,
        &[
            (TankLevel::Basic, 14),
            (TankLevel::Fast, 4),
            (TankLevel::Armor, 2),
        ],
    ),
    (
        "4",
        1,
        &[
            (TankLevel::Power, 10),
            (TankLevel::Fast, 5),
            (TankLevel::Basic, 2),
            (TankLevel::Armor, 3),
        ],
    ),
    (
        "5",
        1,
        &[
            (TankLevel::Power, 5),
            (TankLevel::Armor, 2),
            (TankLevel::Basic, 8),
            (TankLevel::Fast, 5),
        ],
    ),
    (
        "6",
        1,
        &[
            (TankLevel::Power, 7),
            (TankLevel::Fast, 2),
            (TankLevel::Basic, 9),
            (TankLevel::Armor, 2),
        ],
    ),
    (
        "7",
        2,
        &[
            (TankLevel::Basic, 3),
            (TankLevel::Fast, 4),
            (TankLevel::Power, 6),
            (TankLevel::Basic, 7),
        ],
    ),
    (
        "8",
        3,
        &[
            (TankLevel::Power, 7),
            (TankLevel::Armor, 2),
            (TankLevel::Fast, 4),
            (TankLevel::Basic, 7),
        ],
    ),
    (
        "9",
        1,
        &[
            (TankLevel::Fast, 6),
            (TankLevel::Fast, 4),
            (TankLevel::Power, 7),
            (TankLevel::Armor, 3),
        ],
    ),
    (
        "10",
        1,
        &[
            (TankLevel::Basic, 12),
            (TankLevel::Fast, 2),
            (TankLevel::Power, 4),
            (TankLevel::Armor, 2),
        ],
    ),
    (
        "11",
        2,
        &[
            (TankLevel::Fast, 5),
            (TankLevel::Armor, 6),
            (TankLevel::Power, 4),
            (TankLevel::Fast, 5),
        ],
    ),
    (
        "12",
        1,
        &[
            (TankLevel::Power, 8),
            (TankLevel::Fast, 6),
            (TankLevel::Armor, 6),
        ],
    ),
    (
        "13",
        3,
        &[
            (TankLevel::Power, 8),
            (TankLevel::Fast, 8),
            (TankLevel::Armor, 4),
        ],
    ),
    (
        "14",
        3,
        &[
            (TankLevel::Power, 10),
            (TankLevel::Fast, 4),
            (TankLevel::Armor, 6),
        ],
    ),
    (
        "15",
        2,
        &[
            (TankLevel::Basic, 2),
            (TankLevel::Fast, 10),
            (TankLevel::Armor, 8),
        ],
    ),
    (
        "16",
        1,
        &[
            (TankLevel::Basic, 16),
            (TankLevel::Fast, 2),
            (TankLevel::Armor, 2),
        ],
    ),
    (
        "17",
        2,
        &[
            (TankLevel::Armor, 2),
            (TankLevel::Fast, 2),
            (TankLevel::Armor, 8),
            (TankLevel::Basic, 8),
        ],
    ),
    (
        "18",
        2,
        &[
            (TankLevel::Armor, 4),
            (TankLevel::Basic, 2),
            (TankLevel::Power, 6),
            (TankLevel::Fast, 8),
        ],
    ),
    (
        "19",
        3,
        &[
            (TankLevel::Fast, 4),
            (TankLevel::Armor, 8),
            (TankLevel::Basic, 4),
            (TankLevel::Power, 4),
        ],
    ),
    (
        "20",
        4,
        &[
            (TankLevel::Fast, 8),
            (TankLevel::Basic, 2),
            (TankLevel::Power, 2),
            (TankLevel::Armor, 8),
        ],
    ),
    (
        "21",
        3,
        &[
            (TankLevel::Power, 8),
            (TankLevel::Fast, 2),
            (TankLevel::Basic, 6),
            (TankLevel::Armor, 4),
        ],
    ),
    (
        "22",
        3,
        &[
            (TankLevel::Fast, 8),
            (TankLevel::Basic, 6),
            (TankLevel::Power, 2),
            (TankLevel::Armor, 4),
        ],
    ),
    (
        "23",
        2,
        &[
            (TankLevel::Armor, 6),
            (TankLevel::Power, 4),
            (TankLevel::Fast, 10),
        ],
    ),
    (
        "24",
        3,
        &[
            (TankLevel::Power, 4),
            (TankLevel::Armor, 2),
            (TankLevel::Fast, 4),
            (TankLevel::Basic, 10),
        ],
    ),
    (
        "25",
        3,
        &[
            (TankLevel::Power, 2),
            (TankLevel::Fast, 8),
            (TankLevel::Armor, 10),
        ],
    ),
    (
        "26",
        2,
        &[
            (TankLevel::Fast, 6),
            (TankLevel::Armor, 6),
            (TankLevel::Basic, 4),
            (TankLevel::Power, 4),
        ],
    ),
    (
        "27",
        4,
        &[
            (TankLevel::Power, 2),
            (TankLevel::Armor, 8),
            (TankLevel::Fast, 8),
            (TankLevel::Basic, 2),
        ],
    ),
    (
        "28",
        3,
        &[
            (TankLevel::Fast, 2),
            (TankLevel::Armor, 1),
            (TankLevel::Basic, 15),
            (TankLevel::Power, 2),
        ],
    ),
    (
        "29",
        3,
        &[
            (TankLevel::Power, 10),
            (TankLevel::Fast, 4),
            (TankLevel::Armor, 6),
        ],
    ),
    (
        "30",
        2,
        &[
            (TankLevel::Basic, 4),
            (TankLevel::Fast, 8),
            (TankLevel::Power, 4),
            (TankLevel::Armor, 4),
        ],
    ),
    (
        "31",
        2,
        &[
            (TankLevel::Power, 3),
            (TankLevel::Fast, 8),
            (TankLevel::Armor, 6),
            (TankLevel::Power, 3),
        ],
    ),
    (
        "32",
        3,
        &[
            (TankLevel::Armor, 8),
            (TankLevel::Basic, 6),
            (TankLevel::Power, 2),
            (TankLevel::Fast, 4),
        ],
    ),
    (
        "33",
        3,
        &[
            (TankLevel::Fast, 4),
            (TankLevel::Armor, 8),
            (TankLevel::Power, 4),
            (TankLevel::Fast, 4),
        ],
    ),
    (
        "34",
        4,
        &[
            (TankLevel::Power, 4),
            (TankLevel::Fast, 10),
            (TankLevel::Armor, 6),
        ],
    ),
    (
        "35",
        2,
        &[
            (TankLevel::Power, 4),
            (TankLevel::Fast, 6),
            (TankLevel::Armor, 10),
        ],
    ),
];

/// Lit sub-cells per stage: bricks, steels, rivers, snows, forests.
const EXPECTED_TERRAIN: [TerrainSummary; 35] = [
    (880, 8, 0, 0, 0),
    (760, 52, 0, 0, 10),
    (528, 26, 0, 0, 38),
    (1048, 16, 3, 0, 14),
    (552, 26, 15, 0, 0),
    (592, 32, 0, 0, 25),
    (32, 174, 0, 0, 7),
    (608, 20, 22, 0, 15),
    (256, 92, 0, 0, 18),
    (856, 40, 6, 0, 28),
    (624, 38, 0, 0, 39),
    (584, 28, 21, 0, 0),
    (800, 52, 0, 0, 14),
    (688, 28, 6, 0, 20),
    (776, 18, 0, 0, 51),
    (168, 30, 0, 0, 44),
    (664, 20, 0, 52, 0),
    (560, 120, 0, 0, 10),
    (720, 30, 0, 0, 31),
    (480, 26, 16, 0, 16),
    (808, 52, 0, 0, 38),
    (208, 28, 0, 0, 50),
    (64, 98, 0, 0, 21),
    (528, 22, 0, 54, 12),
    (816, 84, 0, 0, 0),
    (160, 64, 12, 0, 22),
    (240, 176, 0, 0, 12),
    (152, 20, 0, 53, 32),
    (256, 36, 24, 0, 22),
    (176, 28, 10, 0, 80),
    (208, 4, 60, 0, 20),
    (552, 22, 0, 79, 0),
    (32, 120, 0, 0, 27),
    (1008, 0, 0, 0, 0),
    (800, 8, 24, 0, 28),
];

fn raw(name: &str) -> RawStageConfig {
    RawStageConfig {
        name: name.to_string(),
        custom: false,
        difficulty: 1,
        map: Vec::new(),
        bots: Vec::new(),
    }
}

fn names(registry: &StageRegistry) -> Vec<&str> {
    registry
        .stages()
        .iter()
        .map(|stage| stage.name.as_str())
        .collect()
}

#[test]
fn test_loads_all_builtin_stages() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    assert_eq!(registry.len(), BUILTIN_STAGE_COUNT);
    assert_eq!(registry.len(), 35);
    for (index, stage) in registry.stages().iter().enumerate() {
        assert_eq!(stage.name, (index + 1).to_string(), "stage {index}");
        assert!(!stage.custom, "stage {} is not custom", stage.name);
    }
}

#[test]
fn test_orders_stage_names_numerically() {
    let registry = StageRegistry::from_stages([raw("10"), raw("2"), raw("1")]);
    assert_eq!(names(&registry), ["1", "2", "10"]);
}

#[test]
fn test_keeps_non_numeric_stage_order() {
    let registry = StageRegistry::from_stages([raw("beta"), raw("alpha"), raw("gamma")]);
    assert_eq!(names(&registry), ["beta", "alpha", "gamma"]);
}

#[test]
fn test_reads_stage_numbers_like_javascript() {
    assert_eq!(stage_number("2"), 2.0);
    assert_eq!(stage_number(" 10 "), 10.0);
    assert_eq!(stage_number(""), 0.0);
    assert_eq!(stage_number("0x10"), 16.0);
    assert_eq!(stage_number("0b101"), 5.0);
    assert_eq!(stage_number("0o17"), 15.0);
    assert_eq!(stage_number("1e2"), 100.0);
    assert_eq!(stage_number(".5"), 0.5);
    assert_eq!(stage_number("5."), 5.0);
    assert_eq!(stage_number("Infinity"), f64::INFINITY);
    assert_eq!(stage_number("-Infinity"), f64::NEG_INFINITY);
    assert!(stage_number("alpha").is_nan());
    assert!(stage_number("inf").is_nan());
    assert!(stage_number("NaN").is_nan());
    assert!(stage_number("-0x10").is_nan());
    assert!(stage_number("0x").is_nan());
    assert!(stage_number("1e").is_nan());
}

#[test]
fn test_finds_stage_by_name() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    let stage = registry.get_stage_by_name("7").expect("stage 7 exists");
    assert_eq!(stage.name, "7");
    assert!(registry.get_stage_by_name("99").is_none());
}

#[test]
fn test_matches_builtin_roster() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    assert_eq!(registry.len(), EXPECTED_ROSTER.len());
    for (index, (name, difficulty, groups)) in EXPECTED_ROSTER.iter().enumerate() {
        let stage = registry.stages().get(index).expect("stage exists");
        assert_eq!(stage.name, *name);
        assert_eq!(stage.difficulty, *difficulty, "stage {name}");
        let parsed = parse_stage_bots(&stage.bots).expect("bot descriptors parse");
        let expected: Vec<BotGroupConfig> = groups
            .iter()
            .map(|(level, count)| BotGroupConfig {
                tank_level: *level,
                count: *count,
            })
            .collect();
        assert_eq!(parsed, expected, "stage {name}");
    }
}

#[test]
fn test_counts_difficulty_distribution() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    let mut counts = [0usize; 4];
    for stage in registry.stages() {
        assert!((1..=4).contains(&stage.difficulty), "stage {}", stage.name);
        counts[usize::from(stage.difficulty) - 1] += 1;
    }
    assert_eq!(counts, [10, 10, 12, 3]);
}

#[test]
fn test_keeps_builtin_map_geometry() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    for stage in registry.stages() {
        assert_eq!(stage.map.len(), 13, "stage {}", stage.name);
        for row in &stage.map {
            assert_eq!(row.chars().count(), 39, "stage {} row {row:?}", stage.name);
            assert_eq!(row.split_whitespace().count(), 13, "stage {}", stage.name);
        }
    }
}

#[test]
fn test_summarizes_builtin_terrain() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    assert_eq!(registry.len(), EXPECTED_TERRAIN.len());
    for (index, (bricks, steels, rivers, snows, forests)) in EXPECTED_TERRAIN.iter().enumerate() {
        let stage = registry.stages().get(index).expect("stage exists");
        let map = parse_stage_map(&stage.map).expect("map parses");
        let mut brick_count = 0;
        map.for_each_brick(|_, _, _| brick_count += 1);
        let mut steel_count = 0;
        map.for_each_steel(|_, _, _| steel_count += 1);
        let mut river_count = 0;
        map.for_each_river(|_, _, _| river_count += 1);
        let mut snow_count = 0;
        map.for_each_snow(|_, _, _| snow_count += 1);
        let mut forest_count = 0;
        map.for_each_forest(|_, _, _| forest_count += 1);
        assert_eq!(
            (
                brick_count,
                steel_count,
                river_count,
                snow_count,
                forest_count
            ),
            (*bricks, *steels, *rivers, *snows, *forests),
            "stage {}",
            stage.name
        );
        assert_eq!(
            map.eagle(),
            Some(Point { x: 96.0, y: 192.0 }),
            "stage {}",
            stage.name
        );
    }
}

#[test]
fn test_parses_every_builtin_stage() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    for stage in registry.stages() {
        let parsed = parse_stage(stage).expect("stage parses");
        assert_eq!(parsed.name, stage.name);
        assert_eq!(parsed.difficulty, stage.difficulty);
        assert!(parsed.terrain.eagle().is_some(), "stage {}", stage.name);
        assert_eq!(parsed.bots.len(), 20, "stage {}", stage.name);
    }
}

#[test]
fn test_expands_stage_one_spawn_order() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    let stage = registry.get_stage_by_name("1").expect("stage 1 exists");
    let parsed = parse_stage(stage).expect("stage parses");
    assert_eq!(parsed.bots.len(), 20);
    assert!(parsed.bots[..18]
        .iter()
        .all(|level| *level == TankLevel::Basic));
    assert!(parsed.bots[18..]
        .iter()
        .all(|level| *level == TankLevel::Fast));
}

#[test]
fn test_keeps_duplicate_bot_groups_separate() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    let stage = registry.get_stage_by_name("7").expect("stage 7 exists");
    let groups = parse_stage_bots(&stage.bots).expect("bots parse");
    assert_eq!(groups.len(), 4);
    assert_eq!(
        groups[0],
        BotGroupConfig {
            tank_level: TankLevel::Basic,
            count: 3
        }
    );
    assert_eq!(
        groups[3],
        BotGroupConfig {
            tank_level: TankLevel::Basic,
            count: 7
        }
    );
}

#[test]
fn test_parses_builtin_stages_with_one_eagle() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    assert_eq!(registry.len(), 35);
    for stage in registry.stages() {
        let parsed =
            parse_stage(stage).unwrap_or_else(|error| panic!("stage {}: {error}", stage.name));
        assert!(parsed.terrain.eagle().is_some(), "stage {}", stage.name);
        assert_eq!(
            parsed.terrain.brick_cells().len(),
            N_BRICK * N_BRICK,
            "stage {}",
            stage.name
        );
        assert_eq!(
            parsed.terrain.steel_cells().len(),
            N_STEEL * N_STEEL,
            "stage {}",
            stage.name
        );
        assert_eq!(
            parsed.terrain.river_cells().len(),
            N_RIVER * N_RIVER,
            "stage {}",
            stage.name
        );
    }
}

#[test]
fn test_parses_stage_one_bot_groups() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    let stage = registry.get_stage_by_name("1").expect("stage 1 exists");
    let groups = parse_stage_bots(&stage.bots).expect("bot groups parse");
    assert_eq!(
        groups,
        vec![
            BotGroupConfig {
                tank_level: TankLevel::Basic,
                count: 18,
            },
            BotGroupConfig {
                tank_level: TankLevel::Fast,
                count: 2,
            },
        ]
    );
    let parsed = parse_stage(stage).expect("stage 1 parses");
    assert_eq!(parsed.bots.len(), 20);
    assert_eq!(
        parsed
            .bots
            .iter()
            .filter(|level| **level == TankLevel::Basic)
            .count(),
        18
    );
    assert_eq!(
        parsed
            .bots
            .iter()
            .filter(|level| **level == TankLevel::Fast)
            .count(),
        2
    );
}

#[test]
fn test_sums_twenty_bots_per_stage() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    for stage in registry.stages() {
        let groups = parse_stage_bots(&stage.bots).expect("bot groups parse");
        let total: u32 = groups.iter().map(|group| group.count).sum();
        assert_eq!(total, 20, "stage {}", stage.name);
    }
}

#[test]
fn test_validates_bot_group_counts() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    let mut raw = registry
        .get_stage_by_name("1")
        .expect("stage 1 exists")
        .clone();
    raw.bots = vec![String::from("99*basic"), String::from("0*fast")];
    let parsed = parse_stage(&raw).expect("valid bot counts parse");
    assert_eq!(parsed.bots.len(), 99);
    for bad in ["1e309*basic", "100*basic", "-1*basic", "1.5*basic"] {
        raw.bots = vec![String::from(bad)];
        assert!(
            matches!(parse_stage(&raw), Err(LoadError::BotDescriptor(_))),
            "{bad} is rejected"
        );
    }
}

#[test]
fn test_holds_builtin_integrity() {
    let registry = StageRegistry::builtin().expect("built-ins load");
    assert_eq!(registry.len(), 35);
    let mut names = Vec::new();
    for stage in registry.stages() {
        names.push(stage.name.clone());
        let map = parse_stage_map(&stage.map).expect("map parses");
        map.for_each_brick(|_, _, index| assert!(index < N_BRICK * N_BRICK));
        map.for_each_steel(|_, _, index| assert!(index < N_STEEL * N_STEEL));
        let groups = parse_stage_bots(&stage.bots).expect("bots parse");
        for group in groups {
            assert!(group.count <= 99, "stage {}", stage.name);
        }
    }
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 35);
}
