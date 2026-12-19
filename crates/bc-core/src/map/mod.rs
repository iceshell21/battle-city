//! Battlefield terrain and stage data.

pub mod stage;
pub mod stage_data;
pub mod terrain;

pub use stage::{expand_bots, parse_stage, parse_stage_bots, parse_stage_map, ParsedStage};
pub use stage_data::{StageRegistry, BUILTIN_STAGE_COUNT};
pub use terrain::{ShovelTarget, TerrainMap};
