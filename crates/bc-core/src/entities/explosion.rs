//! Timed explosion animation entity.

use crate::constants::frame;
use crate::types::{ExplosionShape, Point};

/// Size class of an explosion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExplosionKind {
    /// Short burst used for bullet impacts.
    Small,
    /// Long burst used when a tank is destroyed.
    Big,
}

/// Shape timeline of a small explosion: three frames of 4/3/2 ticks.
pub const SMALL_TIMELINE: [(ExplosionShape, f64); 3] = [
    (ExplosionShape::Small0, frame(4)),
    (ExplosionShape::Small1, frame(3)),
    (ExplosionShape::Small2, frame(2)),
];

/// Shape timeline of a big explosion: six frames of 7/5/7/5/7/5 ticks.
pub const BIG_TIMELINE: [(ExplosionShape, f64); 6] = [
    (ExplosionShape::Small0, frame(7)),
    (ExplosionShape::Small1, frame(5)),
    (ExplosionShape::Small2, frame(7)),
    (ExplosionShape::Big0, frame(5)),
    (ExplosionShape::Big1, frame(7)),
    (ExplosionShape::Small2, frame(5)),
];

/// Total duration of a big explosion in milliseconds.
pub const BIG_EXPLOSION_DURATION: f64 = frame(36);

/// A running explosion animation.
///
/// The center stays fixed while the elapsed time selects the current shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Explosion {
    /// Stable identity, unique within its battle world and never reused.
    pub id: u64,
    /// Horizontal center in pixels.
    pub cx: f64,
    /// Vertical center in pixels.
    pub cy: f64,
    /// Size class.
    pub kind: ExplosionKind,
    elapsed: f64,
    /// Whether the animation has finished playing.
    pub done: bool,
}

impl Explosion {
    /// Starts an explosion at a center point.
    pub fn new(id: u64, center: Point, kind: ExplosionKind) -> Self {
        tracing::trace!(
            id,
            ?kind,
            x = center.x,
            y = center.y,
            "explosion constructed"
        );
        Self {
            id,
            cx: center.x,
            cy: center.y,
            kind,
            elapsed: 0.0,
            done: false,
        }
    }

    /// The timeline of this explosion kind.
    pub fn timeline(&self) -> &'static [(ExplosionShape, f64)] {
        match self.kind {
            ExplosionKind::Small => &SMALL_TIMELINE,
            ExplosionKind::Big => &BIG_TIMELINE,
        }
    }

    /// Total duration of this explosion in milliseconds.
    pub fn total_duration(&self) -> f64 {
        self.timeline().iter().map(|(_, duration)| duration).sum()
    }

    /// The shape to display at the current elapsed time.
    ///
    /// A strictly greater comparison is used, so an elapsed time exactly on a
    /// boundary already shows the next shape; past the end the last shape is
    /// returned.
    pub fn shape(&self) -> ExplosionShape {
        let timeline = self.timeline();
        let mut accumulated = 0.0;
        for (shape, duration) in timeline {
            accumulated += duration;
            if self.elapsed < accumulated {
                return *shape;
            }
        }
        timeline[timeline.len() - 1].0
    }

    /// Advances the animation and marks it done once the timeline ended.
    pub fn advance(&mut self, delta: f64) {
        self.elapsed += delta;
        if self.elapsed >= self.total_duration() {
            self.done = true;
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/entities/explosion.rs"]
mod tests;
