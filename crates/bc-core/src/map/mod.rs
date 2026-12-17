//! Battlefield terrain and stage data.

pub mod stage;
pub mod terrain;

pub use stage::{expand_bots, parse_stage, parse_stage_bots, parse_stage_map, ParsedStage};
pub use terrain::{ShovelTarget, TerrainMap};
