//! Stage map parsing: terrain tokens, brick/steel hex and bot rosters.

use crate::constants::{BLOCK_SIZE, FIELD_BLOCK_SIZE};
use crate::map::terrain::TerrainMap;
use crate::types::{BotGroupConfig, LoadError, Point, RawStageConfig, TankLevel};

/// Maximum number of tanks in one bot group.
pub const MAX_GROUP_COUNT: u32 = 99;

/// Parsed stage ready to build a battlefield.
#[derive(Debug, Clone)]
pub struct ParsedStage {
    /// Display name.
    pub name: String,
    /// Difficulty rating.
    pub difficulty: u8,
    /// Terrain layers with the eagle.
    pub terrain: TerrainMap,
    /// Spawn-order roster.
    pub bots: Vec<TankLevel>,
}

/// Parses a stage from its raw configuration.
pub fn parse_stage(raw: &RawStageConfig) -> Result<ParsedStage, LoadError> {
    tracing::debug!(name = %raw.name, "parsing stage");
    let terrain = parse_stage_map(&raw.map)?;
    let groups = parse_stage_bots(&raw.bots)?;
    Ok(ParsedStage {
        name: raw.name.clone(),
        difficulty: raw.difficulty,
        terrain,
        bots: expand_bots(&groups),
    })
}

/// Expands brick hex: one digit spreads each set bit into a full quadrant.
pub fn parse_brick_bits(text: &str) -> Result<u16, LoadError> {
    let chars: Vec<char> = text.chars().collect();
    match chars.len() {
        1 => {
            let digit =
                u16::from_str_radix(text, 16).map_err(|_| LoadError::BrickHex(text.into()))?;
            let mut bits = 0u16;
            for shift in 0..4 {
                if digit & (1 << shift) != 0 {
                    bits |= match shift {
                        0 => 0xf000,
                        1 => 0x0f00,
                        2 => 0x00f0,
                        _ => 0x000f,
                    };
                }
            }
            Ok(bits)
        }
        4 => u16::from_str_radix(text, 16).map_err(|_| LoadError::BrickHex(text.into())),
        _ => Err(LoadError::BrickHex(text.into())),
    }
}

fn fill_brick(map: &mut TerrainMap, row: usize, col: usize, bits: u16) {
    for quadrant in 0..4usize {
        let nibble = (bits >> (12 - 4 * quadrant)) & 0xf;
        let row_off = (quadrant / 2) * 2;
        let col_off = (quadrant % 2) * 2;
        for bit in 0..4usize {
            if nibble & (1 << bit) != 0 {
                map.set_brick(
                    4 * row + row_off + bit / 2,
                    4 * col + col_off + bit % 2,
                    true,
                );
            }
        }
    }
}

fn fill_steel(map: &mut TerrainMap, row: usize, col: usize, bits: u8) {
    for bit in 0..4usize {
        if bits & (1 << bit) != 0 {
            map.set_steel(2 * row + bit / 2, 2 * col + bit % 2, true);
        }
    }
}

/// Parses the 13x13 map rows into terrain layers.
pub fn parse_stage_map(map: &[String]) -> Result<TerrainMap, LoadError> {
    let mut terrain = TerrainMap::new();
    let n = FIELD_BLOCK_SIZE as usize;
    for row in 0..n {
        let line = map.get(row).map(|l| l.to_lowercase()).unwrap_or_default();
        let items: Vec<&str> = line.split_whitespace().collect();
        for col in 0..n {
            let Some(item) = items.get(col).copied() else {
                return Err(LoadError::MapRow(row));
            };
            let kind = item.chars().next().unwrap_or(' ');
            let rest: String = item.chars().skip(1).collect();
            match kind {
                'b' => {
                    let bits = parse_brick_bits(&rest)?;
                    fill_brick(&mut terrain, row, col, bits);
                }
                't' => {
                    let digit: String = rest.chars().take(1).collect();
                    let bits = u8::from_str_radix(&digit, 16)
                        .map_err(|_| LoadError::MapItem(item.to_string()))?;
                    fill_steel(&mut terrain, row, col, bits);
                }
                'r' => terrain.set_river(row, col, true),
                's' => terrain.set_snow(row, col, true),
                'f' => terrain.set_forest(row, col, true),
                'e' => {
                    if terrain.eagle().is_some() {
                        tracing::error!(row, col, "second eagle in stage map");
                        return Err(LoadError::EagleCount(2));
                    }
                    terrain.set_eagle(Some(Point {
                        x: col as f64 * BLOCK_SIZE,
                        y: row as f64 * BLOCK_SIZE,
                    }));
                }
                'x' => {}
                _ => return Err(LoadError::MapItem(item.to_string())),
            }
        }
    }
    Ok(terrain)
}

/// Parses bot descriptors such as `18*basic` into groups.
///
/// Unlike the reference, count strings must be plain decimal integers.
pub fn parse_stage_bots(descriptors: &[String]) -> Result<Vec<BotGroupConfig>, LoadError> {
    let mut groups = Vec::new();
    for descriptor in descriptors {
        let mut parts = descriptor.split('*');
        let count_str = parts.next().unwrap_or("").trim();
        let level_str = parts.next().unwrap_or("").trim();
        let count: f64 = count_str
            .parse()
            .map_err(|_| LoadError::BotDescriptor(descriptor.clone()))?;
        if !count.is_finite()
            || count.fract() != 0.0
            || !(0.0..=f64::from(MAX_GROUP_COUNT)).contains(&count)
        {
            return Err(LoadError::BotDescriptor(descriptor.clone()));
        }
        let tank_level = match level_str {
            "basic" => TankLevel::Basic,
            "fast" => TankLevel::Fast,
            "power" => TankLevel::Power,
            "armor" => TankLevel::Armor,
            _ => return Err(LoadError::BotDescriptor(descriptor.clone())),
        };
        groups.push(BotGroupConfig {
            tank_level,
            count: count as u32,
        });
    }
    Ok(groups)
}

/// Concatenates each group into the spawn-order queue.
pub fn expand_bots(groups: &[BotGroupConfig]) -> Vec<TankLevel> {
    let mut queue = Vec::new();
    for group in groups {
        for _ in 0..group.count {
            queue.push(group.tank_level);
        }
    }
    queue
}

#[cfg(test)]
#[path = "../../tests/unit/map/stage.rs"]
mod tests;
