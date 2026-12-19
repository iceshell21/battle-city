//! AI helpers and decision rules.

pub mod context;
pub mod controller;
pub mod env;
pub mod spots;

pub use context::{AIContext, SceneWorld};
pub use controller::{TankController, TankIntent};
pub use env::{
    ahead_length, destroyable_threshold, determine_fire, eagle_threshold, get_env, idle_threshold,
    look_ahead, player_tank_threshold, BarrierByDirection, BarrierInfo, BarrierType, ForwardInfo,
    RelativePosition, TankEnv,
};
pub use spots::{
    around, build_spots, down, get_bullet_spot, get_col, get_row, get_tank_spot, left, right,
    spot_to_tank_pos, up, Spot, DIRS, N, PASS_THRESHOLD,
};
