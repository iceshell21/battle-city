//! Mutable tank entity of the battlefield.

use crate::constants::TANK_SIZE;
use crate::physics::movement::TankOccupancy;
use crate::physics::rect::Rect;
use crate::types::{Direction, TankColor, TankLevel, TankSide};
use crate::values::TankStats;

/// A tank on the battlefield.
///
/// The position is the top-left corner of a fixed 16x16 box. Fields are
/// updated in place every tick; everything the simulation needs to remember
/// about a tank lives here.
#[derive(Debug, Clone, PartialEq)]
pub struct Tank {
    /// Stable identity, unique within its battle world and never reused.
    pub id: u64,
    /// Which side the tank fights for.
    pub side: TankSide,
    /// Strength class, upgraded by stars.
    pub level: TankLevel,
    /// Palette used to draw the tank.
    pub color: TankColor,
    /// Direction the tank faces.
    pub direction: Direction,
    /// Left edge in pixels.
    pub x: f64,
    /// Top edge in pixels.
    pub y: f64,
    /// Reserved grid-aligned x coordinate used when turning.
    pub rx: f64,
    /// Reserved grid-aligned y coordinate used when turning.
    pub ry: f64,
    /// Whether the tank translated this tick (drives tread animation).
    pub moving: bool,
    /// Remaining hit points.
    pub hp: u32,
    /// Whether the tank is still in play.
    pub alive: bool,
    /// Remaining ice slide budget in pixels.
    pub slide: f64,
    /// Milliseconds left while frozen; turning still works.
    pub frozen_timeout: f64,
    /// Milliseconds left until the tank may fire again.
    pub cooldown: f64,
    /// Milliseconds of helmet invulnerability left.
    pub helmet_duration: f64,
    /// Whether the tank is currently drawn (flickers while frozen).
    pub visible: bool,
    /// Whether this bot carries a power-up that drops when destroyed.
    pub with_power_up: bool,
    /// Scene time at which the tank entered the field.
    pub born_at: f64,
}

impl Tank {
    /// Creates a tank with the defaults of its side.
    ///
    /// Players are yellow, bots silver; every tank starts facing up at level
    /// `basic` with one hit point, alive and visible.
    pub fn new(id: u64, side: TankSide, x: f64, y: f64) -> Self {
        tracing::trace!(id, ?side, x, y, "tank constructed");
        Self {
            id,
            side,
            level: TankLevel::Basic,
            color: match side {
                TankSide::Player => TankColor::Yellow,
                TankSide::Bot => TankColor::Silver,
            },
            direction: Direction::Up,
            x,
            y,
            rx: x,
            ry: y,
            moving: false,
            hp: 1,
            alive: true,
            slide: 0.0,
            frozen_timeout: 0.0,
            cooldown: 0.0,
            helmet_duration: 0.0,
            visible: true,
            with_power_up: false,
            born_at: 0.0,
        }
    }

    /// The 16x16 collision rectangle.
    pub fn rect(&self) -> Rect {
        Rect::new(self.x, self.y, TANK_SIZE, TANK_SIZE)
    }

    /// The grid-aligned reserved rectangle used for tank-vs-tank blocking.
    pub fn reserved_rect(&self) -> Rect {
        Rect::new(self.rx, self.ry, TANK_SIZE, TANK_SIZE)
    }

    /// Collision view of this tank.
    pub fn occupancy(&self) -> TankOccupancy {
        TankOccupancy {
            id: self.id,
            direction: self.direction,
            rect: self.rect(),
            reserved: self.reserved_rect(),
            alive: self.alive,
        }
    }

    /// Stat-table view of this tank.
    pub fn stats(&self) -> TankStats {
        TankStats::new(self.side, self.level)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/entities/tank.rs"]
mod tests;
