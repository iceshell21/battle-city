//! Spawn-star flicker that holds a not-yet-placed tank.

use crate::constants::{frame, TANK_SIZE};
use crate::entities::Tank;
use crate::physics::rect::Rect;

/// Shape of the spawn star.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlickerShape {
    /// Smallest star.
    Zero,
    /// One step larger.
    One,
    /// Two steps larger.
    Two,
    /// Largest star.
    Three,
}

impl FlickerShape {
    /// Numeric index used by the renderer.
    pub const fn index(self) -> u8 {
        match self {
            Self::Zero => 0,
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
        }
    }
}

/// Spawn-star timeline: shape and duration of each segment.
pub const TIMELINE: [(FlickerShape, f64); 13] = [
    (FlickerShape::Three, frame(3)),
    (FlickerShape::Two, frame(3)),
    (FlickerShape::One, frame(3)),
    (FlickerShape::Zero, frame(3)),
    (FlickerShape::One, frame(3)),
    (FlickerShape::Two, frame(3)),
    (FlickerShape::Three, frame(3)),
    (FlickerShape::Two, frame(3)),
    (FlickerShape::One, frame(3)),
    (FlickerShape::Zero, frame(3)),
    (FlickerShape::One, frame(3)),
    (FlickerShape::Two, frame(3)),
    (FlickerShape::Three, frame(1)),
];

/// Duration of one full spawn-star cycle at speed 1.
///
/// Computed as the left-to-right sum of the timeline segments, matching the
/// exact floating-point order of the specification, so it is `frame(37)`
/// only approximately.
pub const FLICKER_DURATION: f64 = timeline_total();

const fn timeline_total() -> f64 {
    let mut total = 0.0;
    let mut index = 0;
    while index < TIMELINE.len() {
        total += TIMELINE[index].1;
        index += 1;
    }
    total
}

/// Speed that stretches the timeline to exactly `duration` milliseconds.
pub fn speed_for_duration(duration: f64) -> f64 {
    FLICKER_DURATION / duration
}

/// A spawning tank hidden behind the blinking star.
///
/// The tank is owned by the flicker until the spawn completes; `x`, `y` and
/// the collision rectangle proxy its position so the spawn cell can be kept
/// restricted while the animation plays.
#[derive(Debug, Clone, PartialEq)]
pub struct Flicker {
    /// Stable identity, unique within its battle world and never reused.
    pub id: u64,
    /// Tank waiting to enter the field.
    pub tank: Tank,
    speed: f64,
    elapsed: f64,
    /// Whether the animation has finished playing.
    pub done: bool,
}

impl Flicker {
    /// Starts a flicker at speed 1.
    pub fn new(id: u64, tank: Tank) -> Self {
        Self::with_speed(id, tank, 1.0)
    }

    /// Starts a flicker with a custom speed multiplier.
    ///
    /// `speed` must be positive; bot spawns use
    /// `speed_for_duration(BOT_FLICKER_DURATION)`.
    pub fn with_speed(id: u64, tank: Tank, speed: f64) -> Self {
        tracing::trace!(id, tank_id = tank.id, speed, "flicker constructed");
        Self {
            id,
            tank,
            speed,
            elapsed: 0.0,
            done: false,
        }
    }

    /// Playback speed multiplier.
    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// Left edge of the spawning tank.
    pub fn x(&self) -> f64 {
        self.tank.x
    }

    /// Top edge of the spawning tank.
    pub fn y(&self) -> f64 {
        self.tank.y
    }

    /// The 16x16 spawn rectangle, used as a restricted area.
    pub fn rect(&self) -> Rect {
        Rect::new(self.x(), self.y(), TANK_SIZE, TANK_SIZE)
    }

    /// The shape to display at the current elapsed time.
    ///
    /// Every segment duration is divided by the speed; the comparison is
    /// strict, so an elapsed time exactly on a boundary shows the next shape.
    pub fn shape(&self) -> FlickerShape {
        let mut accumulated = 0.0;
        for (shape, duration) in TIMELINE {
            accumulated += duration / self.speed;
            if self.elapsed < accumulated {
                return shape;
            }
        }
        TIMELINE[TIMELINE.len() - 1].0
    }

    /// Advances the animation and marks it done at the scaled duration.
    pub fn advance(&mut self, delta: f64) {
        self.elapsed += delta;
        if self.elapsed >= FLICKER_DURATION / self.speed {
            if !self.done {
                tracing::trace!(id = self.id, "flicker completed");
            }
            self.done = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::BOT_FLICKER_DURATION;
    use crate::types::{TankColor, TankSide};

    fn flicker(speed: f64) -> Flicker {
        let tank = Tank::new(1, TankSide::Bot, 32.0, 48.0);
        Flicker::with_speed(1, tank, speed)
    }

    #[test]
    fn test_timeline_totals_thirty_seven_frames() {
        let total: f64 = TIMELINE.iter().map(|(_, duration)| duration).sum();
        assert_eq!(total, FLICKER_DURATION);
        assert!((FLICKER_DURATION - frame(37)).abs() < 1e-9);
    }

    #[test]
    fn test_shape_sequence_at_boundaries() {
        let mut flicker = flicker(1.0);
        let expected = [
            FlickerShape::Three,
            FlickerShape::Two,
            FlickerShape::One,
            FlickerShape::Zero,
            FlickerShape::One,
            FlickerShape::Two,
            FlickerShape::Three,
            FlickerShape::Two,
            FlickerShape::One,
            FlickerShape::Zero,
            FlickerShape::One,
            FlickerShape::Two,
            FlickerShape::Three,
        ];
        for shape in expected {
            assert_eq!(flicker.shape(), shape);
            flicker.advance(frame(3));
        }
    }

    #[test]
    fn test_speed_stretches_duration() {
        let mut player = flicker(1.0);
        player.advance(FLICKER_DURATION - 1.0);
        assert!(!player.done);
        player.advance(2.0);
        assert!(player.done);

        let speed = speed_for_duration(BOT_FLICKER_DURATION);
        let mut bot = flicker(speed);
        bot.advance(BOT_FLICKER_DURATION - 1.0);
        assert!(!bot.done);
        bot.advance(2.0);
        assert!(bot.done);
    }

    #[test]
    fn test_speed_changes_shape_phase() {
        let speed = speed_for_duration(BOT_FLICKER_DURATION);
        let mut bot = flicker(speed);
        bot.advance(frame(56) / 2.0);
        let halfway = bot.shape();
        let mut player = flicker(1.0);
        player.advance(frame(56) / 2.0);
        assert_ne!(halfway, player.shape());
    }

    #[test]
    fn test_geometry_proxies_the_tank() {
        let flicker = flicker(1.0);
        assert_eq!(flicker.x(), 32.0);
        assert_eq!(flicker.y(), 48.0);
        assert_eq!(flicker.rect(), Rect::new(32.0, 48.0, 16.0, 16.0));
        assert_eq!(flicker.tank.color, TankColor::Silver);
    }

    #[test]
    fn test_shape_index_matches_variant() {
        assert_eq!(FlickerShape::Zero.index(), 0);
        assert_eq!(FlickerShape::One.index(), 1);
        assert_eq!(FlickerShape::Two.index(), 2);
        assert_eq!(FlickerShape::Three.index(), 3);
    }
}
