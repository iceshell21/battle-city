//! AI helpers and decision rules.

pub mod bot_brain;
pub mod context;
pub mod controller;
pub mod defense;
pub mod dig_path;
pub mod eagle_threat;
pub mod env;
pub mod fire_estimate;
pub mod lane;
pub mod path_follower;
pub mod pathfinding;
pub mod self_defense;
pub mod spots;
pub mod teammate_brain;

pub use bot_brain::{
    ramped_chance, random_passable_spot, BotBrain, BotPhase, AIM_CHANCE, AIM_HOLD, AIM_RAMP,
    AIM_RANGE, ATTACK_CHANCE, ATTACK_RAMP, BASE_HIT_PENALTY, DIG_LAYER_COST, DIRECTIONS,
};
pub use context::{AIContext, SceneWorld};
pub use controller::{TankController, TankIntent};
pub use defense::{defense_routes, intercept_spots, to_spot, MAX_ROUTE_COST, MIN_SAVING};
pub use dig_path::{
    dig_distances, dig_path, diggable, has_bricks, DigGraph, DigOptions, BRICK_LAYER_COST,
};
pub use eagle_threat::{
    eagle_fire_spots, eagle_reach_steps, eagle_reach_time, HIT_OFFSET, MAX_BRICKS,
};
pub use env::{
    ahead_length, destroyable_threshold, determine_fire, eagle_threshold, get_env, idle_threshold,
    look_ahead, player_tank_threshold, BarrierByDirection, BarrierInfo, BarrierType, ForwardInfo,
    RelativePosition, TankEnv,
};
pub use fire_estimate::{
    calculate_fire_estimate_map, get_ai_fire_count, get_fire_resist, get_ideal_fire_est_map,
    merge_est_map, EstMap, FireEstimate,
};
pub use lane::{
    brick_in_front, eagle_guard, lane_rect, open_lane, scan_lane, should_dig, LaneHit, LaneHitKind,
    LaneScan, BULLET_OFFSET, BULLET_WIDTH, EPSILON, FRIENDLY_MARGIN,
};
pub use path_follower::{FollowStatus, FollowStep, PathFollower, REACH_EPS};
pub use pathfinding::{find_path, find_path_scored};
pub use self_defense::{
    aim_lane, avoid_aim, can_fire, can_shift, counter_fire, exposure_costs, hold_before_aim,
    incoming_bullet, opposite, shielded, sidestep, steps_into_bullet, DefenseAction, SidestepMode,
    CROSS_RANGE, DUEL_RANGE, EXPOSURE_COST, THREAT_HORIZON,
};
pub use spots::{
    around, build_spots, down, get_bullet_spot, get_col, get_row, get_tank_spot, left, right,
    spot_to_tank_pos, up, Spot, DIRS, N, PASS_THRESHOLD,
};
pub use teammate_brain::TeammateBrain;
