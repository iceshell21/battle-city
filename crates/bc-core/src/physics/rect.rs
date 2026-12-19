//! Rectangles, bounding boxes and bullet motion geometry.

use crate::constants::BULLET_SIZE;
use crate::types::Direction;

/// Axis-aligned rectangle in field pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Horizontal extent.
    pub width: f64,
    /// Vertical extent.
    pub height: f64,
}

impl Rect {
    /// Creates a rectangle.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Minimal bounding rectangle of a set of rectangles.
///
/// With no rectangles the result is the degenerate `(inf, inf, -inf, -inf)`.
pub fn get_mbr(rects: &[Rect]) -> Rect {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for rect in rects {
        min_x = min_x.min(rect.x);
        min_y = min_y.min(rect.y);
        max_x = max_x.max(rect.x + rect.width);
        max_y = max_y.max(rect.y + rect.height);
    }
    Rect::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

/// Bullet geometry: current and previous position, direction and speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BulletMotion {
    /// Current left edge.
    pub x: f64,
    /// Current top edge.
    pub y: f64,
    /// Left edge before the last move.
    pub last_x: f64,
    /// Top edge before the last move.
    pub last_y: f64,
    /// Travel direction.
    pub direction: Direction,
    /// Speed in pixels per millisecond.
    pub speed: f64,
}

impl BulletMotion {
    /// Creates a bullet motion.
    pub const fn new(
        x: f64,
        y: f64,
        last_x: f64,
        last_y: f64,
        direction: Direction,
        speed: f64,
    ) -> Self {
        Self {
            x,
            y,
            last_x,
            last_y,
            direction,
            speed,
        }
    }

    /// Current rectangle.
    pub fn rect(&self) -> Rect {
        Rect::new(self.x, self.y, BULLET_SIZE, BULLET_SIZE)
    }

    /// Rectangle at the previous position.
    pub fn last_rect(&self) -> Rect {
        Rect::new(self.last_x, self.last_y, BULLET_SIZE, BULLET_SIZE)
    }

    /// Rotates the motion 90 degrees clockwise around the origin.
    pub fn rotated(&self) -> Self {
        Self {
            x: -self.y,
            y: self.x,
            last_x: -self.last_y,
            last_y: self.last_x,
            direction: rotate_direction(self.direction),
            speed: self.speed,
        }
    }
}

/// Rotates a direction 90 degrees clockwise.
pub fn rotate_direction(direction: Direction) -> Direction {
    match direction {
        Direction::Up => Direction::Right,
        Direction::Right => Direction::Down,
        Direction::Down => Direction::Left,
        Direction::Left => Direction::Up,
    }
}

/// Swept bounding rectangle between the previous and the current position.
pub fn bullet_mbr(bullet: &BulletMotion) -> Rect {
    get_mbr(&[bullet.last_rect(), bullet.rect()])
}

/// Band rectangle used to clear a wall segment when a bullet explodes.
pub fn spread_bullet(rect: Rect, direction: Direction) -> Rect {
    let v = 4.0 + 0.01;
    let mut spread = rect;
    match direction {
        Direction::Up | Direction::Down => {
            spread.x -= v;
            spread.width += 2.0 * v;
            spread.y -= 0.01;
            spread.height += 0.01;
        }
        Direction::Left | Direction::Right => {
            spread.y -= v;
            spread.height += 2.0 * v;
            spread.x -= 0.01;
            spread.width += 0.01;
        }
    }
    spread
}

#[cfg(test)]
#[path = "../../tests/unit/physics/rect.rs"]
mod tests;
