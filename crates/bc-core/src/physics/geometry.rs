//! Basic geometry predicates and grid helpers.

use crate::constants::FIELD_SIZE;
use crate::physics::rect::Rect;
use crate::types::Direction;

/// Whether `value` lies in `[min - threshold, max + threshold]`.
pub fn between(min: f64, value: f64, max: f64, threshold: f64) -> bool {
    min - threshold <= value && value <= max + threshold
}

/// Axis-aligned overlap test; touching edges collide at threshold 0.
///
/// A negative threshold demands that much real overlap, which cancels
/// floating-point noise.
pub fn test_collide(a: Rect, b: Rect, threshold: f64) -> bool {
    between(a.x - b.width, b.x, a.x + a.width, threshold)
        && between(a.y - b.height, b.y, a.y + a.height, threshold)
}

/// Whether a rectangle lies completely inside the field, exact edges included.
pub fn is_in_field(rect: Rect) -> bool {
    between(0.0, rect.x, FIELD_SIZE - rect.width, 0.0)
        && between(0.0, rect.y, FIELD_SIZE - rect.height, 0.0)
}

/// Rounds to the nearest multiple of 8, ties towards positive infinity.
pub fn round8(value: f64) -> f64 {
    js_round(value / 8.0) * 8.0
}

/// Rounds down to a multiple of 8.
pub fn floor8(value: f64) -> f64 {
    (value / 8.0).floor() * 8.0
}

/// Rounds up to a multiple of 8.
pub fn ceil8(value: f64) -> f64 {
    (value / 8.0).ceil() * 8.0
}

/// Rounding with ties towards positive infinity.
pub fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// Rounds to three decimals with the JavaScript tie rule (ties towards
/// positive infinity), applied to the scaled value.
pub fn round3(value: f64) -> f64 {
    js_round(value * 1000.0) / 1000.0
}

/// Whether a direction is vertical (up or down).
pub fn is_vertical(direction: Direction) -> bool {
    matches!(direction, Direction::Up | Direction::Down)
}

/// Whether two directions are perpendicular.
pub fn is_perpendicular(first: Direction, second: Direction) -> bool {
    is_vertical(first) != is_vertical(second)
}

/// Movement axis of a direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Horizontal movement.
    X,
    /// Vertical movement.
    Y,
}

/// Axis and sign of a direction: up is (Y, -1), down (Y, 1), left (X, -1), right (X, 1).
pub fn get_direction_info(direction: Direction) -> (Axis, i32) {
    match direction {
        Direction::Up => (Axis::Y, -1),
        Direction::Down => (Axis::Y, 1),
        Direction::Left => (Axis::X, -1),
        Direction::Right => (Axis::X, 1),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/physics/geometry.rs"]
mod tests;
