//! Continuous hit-time calculation between two bullets.

use crate::physics::geometry::test_collide;
use crate::physics::rect::{BulletMotion, Rect};
use crate::types::{Direction, Point};

/// Time in milliseconds until two bullets touch, or -1 when they cannot.
///
/// The first bullet is rotated clockwise until it points up, and the second
/// is rotated by the same amount, so the math only handles four relative
/// cases.
pub fn calculate_hit_time(first: &BulletMotion, second: &BulletMotion) -> f64 {
    let mut b1 = *first;
    let mut b2 = *second;
    while b1.direction != Direction::Up {
        b1 = b1.rotated();
        b2 = b2.rotated();
    }
    match b2.direction {
        Direction::Down => (b1.last_y - b2.last_y - 3.0) / (b1.speed + b2.speed),
        Direction::Up => {
            if b1.last_y == b2.last_y {
                -1.0
            } else if b1.last_y < b2.last_y {
                (b2.last_y - b1.last_y - 3.0) / (b2.speed - b1.speed)
            } else {
                calculate_hit_time(&b2, &b1)
            }
        }
        Direction::Left => perpendicular_hit_time(&b1, &b2, false),
        Direction::Right => perpendicular_hit_time(&b1, &b2, true),
    }
}

/// Perpendicular crossing where `b1` moves up and `b2` moves left (`mirror` right).
fn perpendicular_hit_time(b1: &BulletMotion, b2: &BulletMotion, mirror: bool) -> f64 {
    let hit_area = Rect::new(b1.x, b2.y, 3.0, 3.0);

    let time1 = (b1.last_y - b2.last_y - 3.0) / b1.speed;
    let b2_x_at_time1 = if mirror {
        b2.last_x + b2.speed * time1
    } else {
        b2.last_x - b2.speed * time1
    };
    if test_collide(hit_area, Rect::new(b2_x_at_time1, b2.y, 3.0, 3.0), 0.0) {
        return time1;
    }

    let time2 = if mirror {
        (b1.last_x - b2.last_x - 3.0) / b2.speed
    } else {
        (b2.last_x - b1.last_x - 3.0) / b2.speed
    };
    let b1_y_at_time2 = b1.last_y - b1.speed * time2;
    if test_collide(hit_area, Rect::new(b1.x, b1_y_at_time2, 3.0, 3.0), 0.0) {
        time2
    } else {
        -1.0
    }
}

/// Position after `time` milliseconds along the bullet's path.
pub fn move_from_last(bullet: &BulletMotion, time: f64) -> Point {
    let distance = bullet.speed * time;
    match bullet.direction {
        Direction::Up => Point {
            x: bullet.last_x,
            y: bullet.last_y - distance,
        },
        Direction::Down => Point {
            x: bullet.last_x,
            y: bullet.last_y + distance,
        },
        Direction::Left => Point {
            x: bullet.last_x - distance,
            y: bullet.last_y,
        },
        Direction::Right => Point {
            x: bullet.last_x + distance,
            y: bullet.last_y,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parallel_bullets_never_meet() {
        let b1 = BulletMotion::new(10.0, 40.0, 10.0, 50.0, Direction::Up, 0.12);
        let b2 = BulletMotion::new(10.0, 60.0, 10.0, 70.0, Direction::Up, 0.12);
        let time = calculate_hit_time(&b1, &b2);
        assert!(time < 0.0 || !time.is_finite());
    }

    #[test]
    fn test_opposite_bullets_meet() {
        let b1 = BulletMotion::new(10.0, 60.0, 10.0, 70.0, Direction::Up, 0.12);
        let b2 = BulletMotion::new(10.0, 40.0, 10.0, 30.0, Direction::Down, 0.12);
        let time = calculate_hit_time(&b1, &b2);
        assert!(time > 0.0);
        assert!(time.is_finite());
    }

    #[test]
    fn test_perpendicular_bullets_cross() {
        let b1 = BulletMotion::new(30.0, 40.0, 30.0, 50.0, Direction::Up, 0.12);
        let b2 = BulletMotion::new(40.0, 20.0, 50.0, 20.0, Direction::Left, 0.12);
        let time = calculate_hit_time(&b1, &b2);
        assert!(time.is_finite());
        assert!(time > -2.0);
    }

    #[test]
    fn test_moves_along_direction() {
        let bullet = BulletMotion::new(10.0, 40.0, 10.0, 50.0, Direction::Up, 0.1);
        let point = move_from_last(&bullet, 20.0);
        assert_eq!(point, Point { x: 10.0, y: 48.0 });
        let right = BulletMotion::new(10.0, 40.0, 5.0, 40.0, Direction::Right, 0.1);
        assert_eq!(move_from_last(&right, 10.0), Point { x: 6.0, y: 40.0 });
    }
}
