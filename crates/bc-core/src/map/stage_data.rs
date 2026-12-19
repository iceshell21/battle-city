//! Built-in stage registry.
//!
//! The 35 shipped stages are embedded as RON text at compile time, parsed into
//! [`RawStageConfig`] values and ordered numerically by name, mirroring the
//! aggregation rule of the reference implementation: numeric ordering rather
//! than lexicographic, and a stable position for names that do not parse as a
//! number (their comparisons are `NaN`, which sorts as equal).

use std::cmp::Ordering;

use crate::types::{LoadError, RawStageConfig};

/// Number of built-in stages.
pub const BUILTIN_STAGE_COUNT: usize = 35;

/// Embedded RON sources of the built-in stages, in file-number order.
const BUILTIN_STAGE_SOURCES: [&str; BUILTIN_STAGE_COUNT] = [
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-1.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-2.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-3.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-4.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-5.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-6.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-7.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-8.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-9.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-10.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-11.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-12.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-13.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-14.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-15.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-16.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-17.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-18.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-19.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-20.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-21.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-22.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-23.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-24.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-25.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-26.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-27.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-28.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-29.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-30.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-31.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-32.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-33.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-34.ron"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/levels/stage-35.ron"
    )),
];

/// Ordered collection of raw stage definitions.
#[derive(Debug, Clone, Default)]
pub struct StageRegistry {
    stages: Vec<RawStageConfig>,
}

impl StageRegistry {
    /// Loads the 35 built-in stages from the embedded sources.
    pub fn builtin() -> Result<Self, LoadError> {
        tracing::debug!(count = BUILTIN_STAGE_COUNT, "loading built-in stages");
        Self::from_sources(&BUILTIN_STAGE_SOURCES)
    }

    /// Parses RON sources and orders the stages by numeric name.
    pub fn from_sources(sources: &[&str]) -> Result<Self, LoadError> {
        let mut stages = Vec::with_capacity(sources.len());
        for source in sources {
            stages.push(RawStageConfig::from_ron(source)?);
        }
        Ok(Self::from_stages(stages))
    }

    /// Builds a registry from parsed stages, ordered by numeric name.
    pub fn from_stages(stages: impl IntoIterator<Item = RawStageConfig>) -> Self {
        let mut stages: Vec<RawStageConfig> = stages.into_iter().collect();
        stages.sort_by(|a, b| compare_stage_names(&a.name, &b.name));
        tracing::debug!(count = stages.len(), "stage registry assembled");
        Self { stages }
    }

    /// All stages in registry order.
    pub fn stages(&self) -> &[RawStageConfig] {
        &self.stages
    }

    /// Number of registered stages.
    pub fn len(&self) -> usize {
        self.stages.len()
    }

    /// Whether the registry holds no stages.
    pub fn is_empty(&self) -> bool {
        self.stages.is_empty()
    }

    /// First stage whose name equals `name`, if any.
    ///
    /// The reference stringifies both sides, so callers with a numeric stage
    /// number pass its decimal string (`"7"`).
    pub fn get_stage_by_name(&self, name: &str) -> Option<&RawStageConfig> {
        self.stages.iter().find(|stage| stage.name == name)
    }
}

/// Compares two stage names by their numeric value.
///
/// Non-numeric names produce `NaN`; the reference sort treats such a
/// comparison as equal, so the stable order is kept.
fn compare_stage_names(a: &str, b: &str) -> Ordering {
    stage_number(a)
        .partial_cmp(&stage_number(b))
        .unwrap_or(Ordering::Equal)
}

/// Numeric value of a stage name, following the reference `Number(name)`.
fn stage_number(name: &str) -> f64 {
    let text = name.trim();
    if text.is_empty() {
        return 0.0;
    }
    let (sign, signed, body) = match text.as_bytes()[0] {
        b'+' => (1.0, true, &text[1..]),
        b'-' => (-1.0, true, &text[1..]),
        _ => (1.0, false, text),
    };
    if body.eq_ignore_ascii_case("infinity") {
        return sign * f64::INFINITY;
    }
    if !signed {
        if let Some(value) = parse_radix_literal(body) {
            return value;
        }
    }
    if !is_decimal_literal(body) {
        return f64::NAN;
    }
    body.parse::<f64>()
        .map(|value| sign * value)
        .unwrap_or(f64::NAN)
}

/// Parses a `0x`, `0b` or `0o` literal into its numeric value.
fn parse_radix_literal(text: &str) -> Option<f64> {
    let (radix, digits) = radix_prefix(text)?;
    if digits.is_empty() {
        return None;
    }
    let mut value = 0.0;
    for character in digits.chars() {
        let digit = character.to_digit(radix)?;
        value = value * f64::from(radix) + f64::from(digit);
    }
    Some(value)
}

/// Splits a radix prefix off the text, returning the radix and the digits.
fn radix_prefix(text: &str) -> Option<(u32, &str)> {
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0b", 2),
        ("0B", 2),
        ("0o", 8),
        ("0O", 8),
    ] {
        if let Some(digits) = text.strip_prefix(prefix) {
            return Some((radix, digits));
        }
    }
    None
}

/// Whether the text is a decimal literal accepted by `Number`.
fn is_decimal_literal(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut index = 0;
    let mut digits = 0;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        index += 1;
        digits += 1;
    }
    if index < bytes.len() && bytes[index] == b'.' {
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return false;
    }
    if index < bytes.len() && (bytes[index] == b'e' || bytes[index] == b'E') {
        index += 1;
        if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
            index += 1;
        }
        let mut exponent_digits = 0;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
            exponent_digits += 1;
        }
        if exponent_digits == 0 {
            return false;
        }
    }
    index == bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{N_BRICK, N_STEEL};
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
        for (index, (bricks, steels, rivers, snows, forests)) in EXPECTED_TERRAIN.iter().enumerate()
        {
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
}
