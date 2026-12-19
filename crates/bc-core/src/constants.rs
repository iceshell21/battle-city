//! Numeric constants and derived tables of the simulation.
//!
//! Durations are milliseconds as `f64`, matching the fixed 60 fps clock.

use crate::types::{Point, TankLevel};

/// Milliseconds represented by `n` frames at 60 fps.
pub const fn frame(n: u32) -> f64 {
    (1000.0 / 60.0) * n as f64
}

/// Side length of one map block in pixels.
pub const BLOCK_SIZE: f64 = 16.0;
/// Side length of a tank in pixels.
pub const TANK_SIZE: f64 = BLOCK_SIZE;
/// Field size in blocks per axis.
pub const FIELD_BLOCK_SIZE: u32 = 13;
/// Field side length in pixels (13 blocks).
pub const FIELD_SIZE: f64 = BLOCK_SIZE * FIELD_BLOCK_SIZE as f64;
/// Side length of a bullet in pixels.
pub const BULLET_SIZE: f64 = 3.0;
/// Minimum bullet power that destroys steel.
pub const STEEL_POWER: u8 = 3;
/// Freeze duration applied to a teammate hit by friendly fire, in
/// milliseconds.
pub const FREEZE_DURATION: f64 = 1000.0;

/// Score awarded for destroying a bot of the given level.
pub fn kill_score(level: TankLevel) -> u32 {
    match level {
        TankLevel::Basic => 100,
        TankLevel::Fast => 200,
        TankLevel::Power => 300,
        TankLevel::Armor => 400,
    }
}

/// Side length of one brick sub-cell in pixels.
pub const BRICK_SIZE: f64 = 4.0;
/// Side length of one steel sub-cell in pixels.
pub const STEEL_SIZE: f64 = 8.0;
/// Side length of one river sub-cell in pixels.
pub const RIVER_SIZE: f64 = BLOCK_SIZE;
/// Side length of one snow sub-cell in pixels.
pub const SNOW_SIZE: f64 = BLOCK_SIZE;
/// Side length of one forest sub-cell in pixels.
pub const FOREST_SIZE: f64 = BLOCK_SIZE;

/// Number of 4 px brick cells per field axis.
pub const N_BRICK: usize = (FIELD_SIZE / BRICK_SIZE) as usize;
/// Number of 8 px steel cells per field axis.
pub const N_STEEL: usize = (FIELD_SIZE / STEEL_SIZE) as usize;
/// Number of 16 px river cells per field axis.
pub const N_RIVER: usize = (FIELD_SIZE / RIVER_SIZE) as usize;
/// Number of 16 px snow cells per field axis.
pub const N_SNOW: usize = (FIELD_SIZE / SNOW_SIZE) as usize;
/// Number of 16 px forest cells per field axis.
pub const N_FOREST: usize = (FIELD_SIZE / FOREST_SIZE) as usize;

/// Spawn position of player one in pixels.
pub const PLAYER1_SPAWN: Point = Point {
    x: 4.0 * BLOCK_SIZE,
    y: 12.0 * BLOCK_SIZE,
};
/// Spawn position of player two in pixels.
pub const PLAYER2_SPAWN: Point = Point {
    x: 8.0 * BLOCK_SIZE,
    y: 12.0 * BLOCK_SIZE,
};

/// Extra life granted for every multiple of this score.
pub const LIFE_BONUS_SCORE: u32 = 10_000;
/// Bot spawn columns in pixels, used in the order middle, right, left.
pub const BOT_SPAWN_X: [f64; 3] = [6.0 * BLOCK_SIZE, 12.0 * BLOCK_SIZE, 0.0];
/// Indices of the 20-bot roster that carry a power-up.
pub const POWER_UP_BOT_INDICES: [usize; 3] = [3, 10, 17];
/// Bot cap on the field in single player (including spawning and exploding).
pub const MAX_BOT_ON_FIELD_SINGLE: usize = 4;
/// Bot cap on the field in two-player mode.
pub const MAX_BOT_ON_FIELD_MULTI: usize = 6;

/// Bot spawn interval in milliseconds for a stage and player count.
pub fn bot_spawn_interval(stage_number: u32, multi: bool) -> f64 {
    let capped = stage_number.min(35);
    let frames = 190 - 4 * capped - if multi { 20 } else { 0 };
    frame(frames)
}

/// Duration of the bot spawn flicker in milliseconds.
pub const BOT_FLICKER_DURATION: f64 = frame(56);
/// Duration of a score popup in milliseconds.
pub const SCORE_POPUP_DURATION: f64 = frame(48);
/// Score awarded for collecting a power-up.
pub const POWER_UP_SCORE: u32 = 500;
/// Initial number of lives per player.
pub const INITIAL_LIVES: u32 = 3;
/// Invulnerability granted on spawn, in milliseconds.
pub const SPAWN_HELMET_DURATION: f64 = frame(135);

/// Autopilot engagement delay after stage start, in milliseconds.
pub const AUTOPILOT_START_MS: f64 = 2000.0;
/// Autopilot engagement delay after the last keypress, in milliseconds.
pub const AUTOPILOT_IDLE_MS: f64 = 5000.0;

/// Timeout after which the AI considers itself stuck, in milliseconds.
pub const BLOCK_TIMEOUT_MS: f64 = 200.0;
/// Displacement below which the AI is considered not to have moved.
pub const BLOCK_DISTANCE_THRESHOLD: f64 = 0.01;

/// Extra score when an armor tank collects a star.
pub const STAR_ARMOR_SCORE: u32 = 5000;
/// Number of timer freeze decrements.
pub const TIMER_FREEZE_TICKS: u32 = 10;
/// Interval between timer freeze decrements, in milliseconds.
pub const TIMER_FREEZE_TICK_MS: f64 = frame(64);

/// Slide amount when starting to slide on ice, in pixels.
pub const SNOW_SLIDE_START: f64 = 16.0;
/// Slide amount below which the direction lock is released, in pixels.
pub const SNOW_SLIDE_LOCK: f64 = 8.0;

/// Invulnerability duration of the helmet power-up, in milliseconds.
pub const HELMET_POWERUP_DURATION: f64 = frame(630);
/// Duration of steel eagle walls from the shovel power-up, in milliseconds.
pub const SHOVEL_STEEL_DURATION: f64 = frame(1076);
/// Blink interval before shovel walls revert, in milliseconds.
pub const SHOVEL_BLINK_INTERVAL: f64 = frame(16);
/// Number of shovel blinks before reverting.
pub const SHOVEL_BLINK_TIMES: u32 = 6;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_computes_frame_milliseconds() {
        assert_eq!(frame(60), (1000.0 / 60.0) * 60.0);
        assert_eq!(frame(0), 0.0);
    }

    #[test]
    fn test_matches_field_geometry() {
        assert_eq!(FIELD_SIZE, 208.0);
        assert_eq!(TANK_SIZE, 16.0);
        assert_eq!(N_BRICK, 52);
        assert_eq!(N_STEEL, 26);
        assert_eq!(N_RIVER, 13);
        assert_eq!(N_SNOW, 13);
        assert_eq!(N_FOREST, 13);
    }

    #[test]
    fn test_maps_kill_scores() {
        assert_eq!(kill_score(TankLevel::Basic), 100);
        assert_eq!(kill_score(TankLevel::Fast), 200);
        assert_eq!(kill_score(TankLevel::Power), 300);
        assert_eq!(kill_score(TankLevel::Armor), 400);
    }

    #[test]
    fn test_shortens_spawn_interval_per_stage() {
        assert_eq!(bot_spawn_interval(1, false), frame(186));
        assert_eq!(bot_spawn_interval(1, true), frame(166));
        assert_eq!(bot_spawn_interval(35, false), frame(50));
        assert_eq!(bot_spawn_interval(99, false), frame(50));
    }
}
