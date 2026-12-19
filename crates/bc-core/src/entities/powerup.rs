//! Mutable power-up entity.

use crate::constants::BLOCK_SIZE;
use crate::physics::rect::Rect;
use crate::types::PowerUpName;

/// A collectible power-up lying on the field.
///
/// It is drawn as a 16x16 block but can only be picked up in its centered
/// 8x8 area.
#[derive(Debug, Clone, PartialEq)]
pub struct PowerUp {
    /// Stable identity, unique within its battle world and never reused.
    pub id: u64,
    /// Which power-up this is.
    pub name: PowerUpName,
    /// Left edge in pixels.
    pub x: f64,
    /// Top edge in pixels.
    pub y: f64,
    /// Whether the power-up is currently drawn.
    pub visible: bool,
    /// Milliseconds accumulated towards the next blink toggle.
    pub blink_timer: f64,
    /// Whether the power-up is marked for removal.
    pub dead: bool,
}

impl PowerUp {
    /// Creates a visible, blinking power-up at a position.
    pub fn new(id: u64, name: PowerUpName, x: f64, y: f64) -> Self {
        tracing::trace!(id, ?name, x, y, "power-up constructed");
        Self {
            id,
            name,
            x,
            y,
            visible: true,
            blink_timer: 0.0,
            dead: false,
        }
    }

    /// The centered 8x8 pickup rectangle.
    pub fn pickup_rect(&self) -> Rect {
        Rect::new(
            self.x + BLOCK_SIZE / 4.0,
            self.y + BLOCK_SIZE / 4.0,
            BLOCK_SIZE / 2.0,
            BLOCK_SIZE / 2.0,
        )
    }
}

#[cfg(test)]
#[path = "../../tests/unit/entities/powerup.rs"]
mod tests;
