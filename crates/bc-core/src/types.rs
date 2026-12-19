//! Shared data types of the deterministic core.

use serde::{Deserialize, Serialize};

/// Cardinal direction of a tank or a bullet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    /// Upwards on the field.
    Up,
    /// Downwards on the field.
    Down,
    /// Leftwards on the field.
    Left,
    /// Rightwards on the field.
    Right,
}

impl Direction {
    /// All directions in canonical order.
    pub const ALL: [Self; 4] = [Self::Up, Self::Down, Self::Left, Self::Right];
}

/// Strength class of a tank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TankLevel {
    /// Slowest tank with a single weak bullet.
    Basic,
    /// Fast tank with the lowest-tier bullet.
    Fast,
    /// Tank with a faster, stronger bullet.
    Power,
    /// Heaviest tank whose bullet can break steel.
    Armor,
}

impl TankLevel {
    /// All levels in ascending order.
    pub const ALL: [Self; 4] = [Self::Basic, Self::Fast, Self::Power, Self::Armor];
}

/// Color scheme of a tank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TankColor {
    /// Yellow scheme.
    Yellow,
    /// Green scheme.
    Green,
    /// Silver scheme.
    Silver,
    /// Red scheme.
    Red,
}

/// Which side a tank fights for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TankSide {
    /// Human-controlled player tank.
    Player,
    /// Computer-controlled enemy tank.
    Bot,
}

/// Terrain or object stored in one stage map cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MapItemType {
    /// Empty ground.
    Empty,
    /// The eagle base.
    Eagle,
    /// Destructible brick.
    Brick,
    /// Indestructible steel.
    Steel,
    /// Water that blocks tanks but not bullets.
    River,
    /// Slippery snow.
    Snow,
    /// Trees that hide tanks.
    Forest,
}

/// A position or size on the field in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Point {
    /// Horizontal coordinate in pixels.
    pub x: f64,
    /// Vertical coordinate in pixels.
    pub y: f64,
}

/// Movement intent of one tank for one tick; `None` means stop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    /// Turn towards a direction without moving.
    Turn {
        /// Target direction.
        direction: Direction,
    },
    /// Drive forward, optionally limited to a maximum distance in pixels.
    Forward {
        /// Maximum distance of this move, or `None` for the full speed.
        max_distance: Option<f64>,
    },
}

/// Shape of an explosion animation frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExplosionShape {
    /// First small explosion frame.
    Small0,
    /// Second small explosion frame.
    Small1,
    /// Third small explosion frame.
    Small2,
    /// First big explosion frame.
    Big0,
    /// Second big explosion frame.
    Big1,
}

/// One of the six collectible power-ups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PowerUpName {
    /// Extra life.
    Tank,
    /// Weapon upgrade.
    Star,
    /// Destroys every bot on the field.
    Grenade,
    /// Freezes bots for a while.
    Timer,
    /// Temporary invulnerability.
    Helmet,
    /// Turns the eagle walls into steel for a while.
    Shovel,
}

/// Output interface for sound effects.
pub trait AudioPort {
    /// Plays a named sound effect.
    fn play(&mut self, name: SoundName);
}

/// Sound effect names of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SoundName {
    /// Stage entry jingle.
    StageStart,
    /// Game over jingle.
    GameOver,
    /// A bullet was fired.
    BulletShot,
    /// A bullet hit something lightly.
    BulletHit1,
    /// A bullet hit something heavily.
    BulletHit2,
    /// A small explosion.
    Explosion1,
    /// A big explosion.
    Explosion2,
    /// The game was paused.
    Pause,
    /// A power-up appeared.
    PowerupAppear,
    /// A power-up was collected.
    PowerupPick,
    /// Statistics screen sound.
    Statistics1,
    /// Ice sliding sound.
    SnowSlide,
}

/// One group of enemy tanks in a stage roster.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotGroupConfig {
    /// Tank level of the group.
    pub tank_level: TankLevel,
    /// Number of tanks in the group.
    pub count: u32,
}

/// Raw stage definition as stored in level data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawStageConfig {
    /// Display name of the stage.
    pub name: String,
    /// Whether this is a user-made stage.
    #[serde(default)]
    pub custom: bool,
    /// Difficulty rating from 1 to 4.
    pub difficulty: u8,
    /// Map rows of single-character tokens.
    pub map: Vec<String>,
    /// Bot descriptors such as `18*basic`.
    pub bots: Vec<String>,
}

/// Errors produced while loading stage data.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The RON text could not be parsed.
    #[error("invalid stage RON: {0}")]
    Ron(#[from] ron::error::SpannedError),
    /// The difficulty field is outside 1..=4.
    #[error("difficulty {0} is outside 1..=4")]
    Difficulty(u8),
    /// A bot descriptor is invalid.
    #[error("invalid bot descriptor: {0}")]
    BotDescriptor(String),
    /// The map contains an unknown token.
    #[error("unknown map token: {0}")]
    MapItem(String),
    /// A map row is missing or shorter than the field.
    #[error("invalid map row {0}")]
    MapRow(usize),
    /// A brick hex string is invalid.
    #[error("invalid brick hex: {0}")]
    BrickHex(String),
    /// The map does not contain exactly one eagle.
    #[error("expected exactly one eagle, found {0}")]
    EagleCount(usize),
}

impl RawStageConfig {
    /// Parses and validates a stage definition from RON text.
    pub fn from_ron(text: &str) -> Result<Self, LoadError> {
        tracing::debug!(len = text.len(), "parsing stage config");
        let config: Self = match ron::from_str(text) {
            Ok(config) => config,
            Err(error) => {
                tracing::error!(len = text.len(), error = %error, "stage config parse failed");
                return Err(LoadError::Ron(error));
            }
        };
        if !(1..=4).contains(&config.difficulty) {
            tracing::error!(
                difficulty = config.difficulty,
                "stage difficulty out of range"
            );
            return Err(LoadError::Difficulty(config.difficulty));
        }
        tracing::debug!(name = %config.name, rows = config.map.len(), "stage config parsed");
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_round_trips_point_through_ron() {
        let point = Point { x: 64.0, y: 192.0 };
        let text = ron::to_string(&point).expect("point serializes");
        let back: Point = ron::from_str(&text).expect("point deserializes");
        assert_eq!(point, back);
    }

    #[test]
    fn test_round_trips_bot_group_through_ron() {
        let group = BotGroupConfig {
            tank_level: TankLevel::Fast,
            count: 18,
        };
        let text = ron::to_string(&group).expect("group serializes");
        let back: BotGroupConfig = ron::from_str(&text).expect("group deserializes");
        assert_eq!(group, back);
    }

    #[test]
    fn test_loads_valid_stage_from_ron() {
        let text = r#"(name: "Stage 1", difficulty: 2, map: ["XEB"], bots: ["18*basic"])"#;
        let stage = RawStageConfig::from_ron(text).expect("stage parses");
        assert_eq!(stage.name, "Stage 1");
        assert_eq!(stage.difficulty, 2);
        assert!(!stage.custom);
        assert_eq!(stage.map, vec!["XEB".to_string()]);
    }

    #[test]
    fn test_rejects_invalid_ron() {
        let error = RawStageConfig::from_ron("(name: ").expect_err("invalid ron is rejected");
        assert!(matches!(error, LoadError::Ron(_)));
    }

    #[test]
    fn test_rejects_difficulty_out_of_range() {
        let text = r#"(name: "Stage 1", difficulty: 5, map: [], bots: [])"#;
        let error = RawStageConfig::from_ron(text).expect_err("difficulty 5 is rejected");
        assert!(matches!(error, LoadError::Difficulty(5)));
        let text = r#"(name: "Stage 1", difficulty: 0, map: [], bots: [])"#;
        let error = RawStageConfig::from_ron(text).expect_err("difficulty 0 is rejected");
        assert!(matches!(error, LoadError::Difficulty(0)));
    }

    #[test]
    fn test_accepts_difficulty_bounds() {
        for difficulty in [1, 4] {
            let text = format!(r#"(name: "Stage", difficulty: {difficulty}, map: [], bots: [])"#);
            let stage = RawStageConfig::from_ron(&text).expect("difficulty is in range");
            assert_eq!(stage.difficulty, difficulty);
        }
    }

    #[test]
    fn test_tolerates_custom_flag() {
        let text =
            r#"(name: "custom", custom: true, difficulty: 3, map: ["X  "], bots: ["1*basic"])"#;
        let stage = RawStageConfig::from_ron(text).expect("custom stage parses");
        assert!(stage.custom);
        let text = r#"(name: "1", difficulty: 1, map: [], bots: [])"#;
        let stage = RawStageConfig::from_ron(text).expect("built-in stage parses");
        assert!(!stage.custom);
    }

    #[test]
    fn test_round_trips_stage_config_through_ron() {
        let stage = RawStageConfig {
            name: String::from("1"),
            custom: false,
            difficulty: 2,
            map: vec![String::from("X  X  "), String::from("E  X  ")],
            bots: vec![String::from("18*basic"), String::from("2*fast")],
        };
        let text = ron::to_string(&stage).expect("stage serializes");
        let back = RawStageConfig::from_ron(&text).expect("stage deserializes");
        assert_eq!(stage, back);
    }
}
