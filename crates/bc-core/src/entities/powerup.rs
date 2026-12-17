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
mod tests {
    use super::*;

    #[test]
    fn test_pickup_rect_is_centered_eight_square() {
        let power_up = PowerUp::new(1, PowerUpName::Star, 64.0, 96.0);
        assert_eq!(power_up.pickup_rect(), Rect::new(68.0, 100.0, 8.0, 8.0));
    }

    #[test]
    fn test_starts_visible_and_alive() {
        let power_up = PowerUp::new(2, PowerUpName::Grenade, 0.0, 0.0);
        assert!(power_up.visible);
        assert!(!power_up.dead);
        assert_eq!(power_up.blink_timer, 0.0);
    }
}
