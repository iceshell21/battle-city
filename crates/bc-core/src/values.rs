//! Tank stat tables: speed, bullet parameters and limits.

use crate::types::{TankLevel, TankSide};

/// Minimal tank attributes needed by the stat tables.
///
/// The full tank entity belongs to the battle simulation; the stat tables
/// only need the side and the strength level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TankStats {
    /// Which side the tank fights for.
    pub side: TankSide,
    /// Strength class of the tank.
    pub level: TankLevel,
}

impl TankStats {
    /// Creates a stats view for a side and a level.
    pub const fn new(side: TankSide, level: TankLevel) -> Self {
        Self { side, level }
    }
}

/// Movement speed in pixels per millisecond.
pub fn move_speed(tank: TankStats) -> f64 {
    match (tank.side, tank.level) {
        (TankSide::Player, _) => 0.045,
        (TankSide::Bot, TankLevel::Fast) => 0.06,
        (TankSide::Bot, _) => 0.03,
    }
}

/// Bullet speed in pixels per millisecond.
pub fn bullet_speed(tank: TankStats) -> f64 {
    match (tank.side, tank.level) {
        (TankSide::Player, TankLevel::Basic) => 0.12,
        (TankSide::Player, _) => 0.18,
        (TankSide::Bot, TankLevel::Basic) => 0.12,
        (TankSide::Bot, TankLevel::Power) => 0.24,
        (TankSide::Bot, _) => 0.18,
    }
}

/// Bullet power: 3 for a player armor tank, 2 for a bot power tank, else 1.
pub fn bullet_power(tank: TankStats) -> u8 {
    match (tank.side, tank.level) {
        (TankSide::Player, TankLevel::Armor) => 3,
        (TankSide::Bot, TankLevel::Power) => 2,
        _ => 1,
    }
}

/// Delay between shots in milliseconds.
pub fn bullet_interval(tank: TankStats) -> f64 {
    match tank.level {
        TankLevel::Basic => 300.0,
        _ => 200.0,
    }
}

/// Maximum number of bullets alive at once.
pub fn bullet_limit(tank: TankStats) -> u32 {
    match (tank.side, tank.level) {
        (TankSide::Bot, _) | (_, TankLevel::Basic) | (_, TankLevel::Fast) => 1,
        _ => 2,
    }
}

#[cfg(test)]
#[path = "../tests/unit/values.rs"]
mod tests;
