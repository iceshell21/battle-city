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
mod tests {
    use super::*;

    #[test]
    fn test_moves_players_faster_than_bots() {
        for level in TankLevel::ALL {
            let player = TankStats::new(TankSide::Player, level);
            let bot = TankStats::new(TankSide::Bot, level);
            assert_eq!(move_speed(player), 0.045);
            assert!(move_speed(bot) <= 0.06);
        }
        assert_eq!(
            move_speed(TankStats::new(TankSide::Bot, TankLevel::Fast)),
            0.06
        );
        assert_eq!(
            move_speed(TankStats::new(TankSide::Bot, TankLevel::Basic)),
            0.03
        );
    }

    #[test]
    fn test_scales_bullet_speed_by_side_and_level() {
        let speed = |side, level| bullet_speed(TankStats::new(side, level));
        assert_eq!(speed(TankSide::Player, TankLevel::Basic), 0.12);
        assert_eq!(speed(TankSide::Player, TankLevel::Fast), 0.18);
        assert_eq!(speed(TankSide::Player, TankLevel::Armor), 0.18);
        assert_eq!(speed(TankSide::Bot, TankLevel::Basic), 0.12);
        assert_eq!(speed(TankSide::Bot, TankLevel::Power), 0.24);
        assert_eq!(speed(TankSide::Bot, TankLevel::Fast), 0.18);
        assert_eq!(speed(TankSide::Bot, TankLevel::Armor), 0.18);
    }

    #[test]
    fn test_awards_armor_piercing_power() {
        assert_eq!(
            bullet_power(TankStats::new(TankSide::Player, TankLevel::Armor)),
            3
        );
        assert_eq!(
            bullet_power(TankStats::new(TankSide::Bot, TankLevel::Power)),
            2
        );
        assert_eq!(
            bullet_power(TankStats::new(TankSide::Player, TankLevel::Basic)),
            1
        );
        assert_eq!(
            bullet_power(TankStats::new(TankSide::Bot, TankLevel::Armor)),
            1
        );
    }

    #[test]
    fn test_shortens_interval_for_upgraded_tanks() {
        assert_eq!(
            bullet_interval(TankStats::new(TankSide::Player, TankLevel::Basic)),
            300.0
        );
        assert_eq!(
            bullet_interval(TankStats::new(TankSide::Player, TankLevel::Power)),
            200.0
        );
        assert_eq!(
            bullet_interval(TankStats::new(TankSide::Bot, TankLevel::Basic)),
            300.0
        );
        assert_eq!(
            bullet_interval(TankStats::new(TankSide::Bot, TankLevel::Armor)),
            200.0
        );
    }

    #[test]
    fn test_limits_upgraded_player_bullets() {
        assert_eq!(
            bullet_limit(TankStats::new(TankSide::Player, TankLevel::Basic)),
            1
        );
        assert_eq!(
            bullet_limit(TankStats::new(TankSide::Player, TankLevel::Fast)),
            1
        );
        assert_eq!(
            bullet_limit(TankStats::new(TankSide::Player, TankLevel::Power)),
            2
        );
        assert_eq!(
            bullet_limit(TankStats::new(TankSide::Player, TankLevel::Armor)),
            2
        );
        assert_eq!(
            bullet_limit(TankStats::new(TankSide::Bot, TankLevel::Armor)),
            1
        );
    }
}
