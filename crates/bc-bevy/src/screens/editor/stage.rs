//! Editor stage model and conversion to and from the raw stage format.
//!
//! The editor keeps one [`MapItem`] per 16x16 block: the terrain kind plus a
//! 4-bit quadrant mask for brick and steel (1 top-left, 2 top-right,
//! 4 bottom-left, 8 bottom-right). Reading a raw stage is lossy: any surviving
//! sub-cell marks its whole 8x8 quadrant.

use bc_core::constants::FIELD_BLOCK_SIZE;
use bc_core::map::{parse_stage_bots, parse_stage_map};
use bc_core::types::{BotGroupConfig, LoadError, MapItemType, RawStageConfig, TankLevel};

/// Number of blocks per field axis.
const BLOCKS: usize = FIELD_BLOCK_SIZE as usize;

/// One map block of the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapItem {
    /// Terrain kind of the block.
    pub kind: MapItemType,
    /// Quadrant mask, meaningful only for brick and steel.
    pub hex: u8,
}

impl MapItem {
    /// Empty block with every quadrant set.
    pub const EMPTY: Self = Self {
        kind: MapItemType::Empty,
        hex: 0xf,
    };
}

/// Editable stage: name, difficulty, 13x13 blocks and four bot groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorStage {
    /// Display name; the pixel font is lowercase, so saves lowercase it.
    pub name: String,
    /// Difficulty rating.
    pub difficulty: u8,
    /// Blocks in row-major order.
    pub items: Vec<MapItem>,
    /// Bot groups, always four entries in the editor.
    pub bots: Vec<BotGroupConfig>,
}

impl EditorStage {
    /// Total bot count over the four groups.
    pub fn total_bots(&self) -> u32 {
        self.bots.iter().map(|group| group.count).sum()
    }

    /// Whether an eagle block exists.
    pub fn has_eagle(&self) -> bool {
        self.items
            .iter()
            .any(|item| item.kind == MapItemType::Eagle)
    }
}

/// Maximum number of bot groups the editor can display.
pub const MAX_BOT_GROUPS: usize = 4;

/// Default bot roster of the editor: the classic 20 tanks.
pub fn default_bots() -> Vec<BotGroupConfig> {
    [
        (TankLevel::Basic, 10),
        (TankLevel::Fast, 4),
        (TankLevel::Power, 4),
        (TankLevel::Armor, 2),
    ]
    .into_iter()
    .map(|(tank_level, count)| BotGroupConfig { tank_level, count })
    .collect()
}

/// Fresh stage: empty name, difficulty 1, empty blocks and the default bots.
pub fn empty_editor_stage() -> EditorStage {
    EditorStage {
        name: String::new(),
        difficulty: 1,
        items: vec![MapItem::EMPTY; BLOCKS * BLOCKS],
        bots: default_bots(),
    }
}

/// Error converting a raw stage into the editor.
#[derive(Debug, thiserror::Error)]
pub enum EditorError {
    /// The raw stage is invalid.
    #[error("invalid stage: {0}")]
    Load(#[from] LoadError),
    /// The stage has more bot groups than the editor can display.
    #[error("Editor supports at most 4 bot groups")]
    TooManyBotGroups,
}

/// Adds one quadrant bit to a block, merging with an existing same-kind item.
fn add_quadrant(items: &mut [MapItem], block: usize, kind: MapItemType, bit: u8) {
    let item = &mut items[block];
    if item.kind == kind {
        item.hex |= bit;
    } else {
        *item = MapItem { kind, hex: bit };
    }
}

/// Rebuilds the editor stage from a raw stage.
pub fn raw_to_editor(raw: &RawStageConfig) -> Result<EditorStage, EditorError> {
    let terrain = parse_stage_map(&raw.map)?;
    let groups = parse_stage_bots(&raw.bots)?;
    if groups.len() > MAX_BOT_GROUPS {
        return Err(EditorError::TooManyBotGroups);
    }
    let mut items = vec![MapItem::EMPTY; BLOCKS * BLOCKS];
    terrain.for_each_brick(|x, y, _| {
        let row = y as usize / 4;
        let col = x as usize / 4;
        let block = (row / 4) * BLOCKS + col / 4;
        let bit = 1u8 << (2 * ((row / 2) % 2) + ((col / 2) % 2));
        add_quadrant(&mut items, block, MapItemType::Brick, bit);
    });
    terrain.for_each_steel(|x, y, _| {
        let row = y as usize / 8;
        let col = x as usize / 8;
        let block = (row / 2) * BLOCKS + col / 2;
        let bit = 1u8 << (2 * (row % 2) + (col % 2));
        add_quadrant(&mut items, block, MapItemType::Steel, bit);
    });
    terrain.for_each_river(|x, y, _| {
        items[(y as usize / 16) * BLOCKS + x as usize / 16] = MapItem {
            kind: MapItemType::River,
            hex: 0xf,
        };
    });
    terrain.for_each_forest(|x, y, _| {
        items[(y as usize / 16) * BLOCKS + x as usize / 16] = MapItem {
            kind: MapItemType::Forest,
            hex: 0xf,
        };
    });
    terrain.for_each_snow(|x, y, _| {
        items[(y as usize / 16) * BLOCKS + x as usize / 16] = MapItem {
            kind: MapItemType::Snow,
            hex: 0xf,
        };
    });
    if let Some(eagle) = terrain.eagle() {
        let block = (eagle.y as usize / 16) * BLOCKS + eagle.x as usize / 16;
        items[block] = MapItem {
            kind: MapItemType::Eagle,
            hex: 0xf,
        };
    }
    let mut bots = groups;
    while bots.len() < MAX_BOT_GROUPS {
        bots.push(BotGroupConfig {
            tank_level: TankLevel::Basic,
            count: 0,
        });
    }
    bevy::log::debug!(
        name = %raw.name,
        bot_groups = bots.len(),
        "raw stage loaded into the editor"
    );
    Ok(EditorStage {
        name: raw.name.clone(),
        difficulty: raw.difficulty,
        items,
        bots,
    })
}

/// Display name of a tank level in stage descriptors.
pub fn tank_level_name(level: TankLevel) -> &'static str {
    match level {
        TankLevel::Basic => "basic",
        TankLevel::Fast => "fast",
        TankLevel::Power => "power",
        TankLevel::Armor => "armor",
    }
}

/// Tank level by descriptor name.
pub fn tank_level_from_name(name: &str) -> Option<TankLevel> {
    TankLevel::ALL
        .into_iter()
        .find(|level| tank_level_name(*level) == name)
}

/// Letter of an item kind in the editor map rows.
pub fn item_letter(kind: MapItemType) -> char {
    match kind {
        MapItemType::Empty => 'X',
        MapItemType::Eagle => 'E',
        MapItemType::Brick => 'B',
        MapItemType::Steel => 'T',
        MapItemType::River => 'R',
        MapItemType::Snow => 'S',
        MapItemType::Forest => 'F',
    }
}

/// One item as a short token: brick/steel carry their hex, a zero mask is
/// empty, every other kind is its letter.
pub fn serialize_item(item: &MapItem) -> String {
    match item.kind {
        MapItemType::Brick | MapItemType::Steel if item.hex > 0 => {
            format!("{}{:x}", item_letter(item.kind), item.hex)
        }
        MapItemType::Brick | MapItemType::Steel => String::from("X"),
        kind => String::from(item_letter(kind)),
    }
}

/// Serializes the editor stage back into the raw stage format.
///
/// The name is lowercased (the pixel font only has lowercase glyphs), empty bot
/// groups are dropped and no `custom` flag is set.
pub fn editor_to_raw(stage: &EditorStage) -> RawStageConfig {
    let map = (0..BLOCKS)
        .map(|row| {
            stage.items[row * BLOCKS..(row + 1) * BLOCKS]
                .iter()
                .map(|item| format!("{:<3}", serialize_item(item)))
                .collect()
        })
        .collect();
    RawStageConfig {
        name: stage.name.to_lowercase(),
        custom: false,
        difficulty: stage.difficulty,
        map,
        bots: stage
            .bots
            .iter()
            .filter(|group| group.count > 0)
            .map(|group| format!("{}*{}", group.count, tank_level_name(group.tank_level)))
            .collect(),
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/editor/stage.rs"]
mod tests;
