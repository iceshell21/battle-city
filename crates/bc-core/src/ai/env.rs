//! Environment perception of a bot: relative positions, barriers and the
//! probabilistic fire decision.

use crate::constants::{BLOCK_SIZE, BRICK_SIZE, FIELD_SIZE, RIVER_SIZE, STEEL_SIZE, TANK_SIZE};
use crate::entities::Tank;
use crate::map::TerrainMap;
use crate::physics::geometry::{get_direction_info, Axis};
use crate::physics::rect::Rect;
use crate::types::{Direction, Point, TankSide};

/// Kind of the nearest barrier in one direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarrierType {
    /// Field border.
    Border,
    /// Steel block.
    Steel,
    /// River.
    River,
    /// Brick block.
    Brick,
}

/// Nearest barrier in one direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarrierInfo {
    /// What kind of barrier it is.
    pub kind: BarrierType,
    /// Distance in pixels from the tank to the barrier.
    pub length: f64,
}

/// Barriers of the four directions, built in up, down, left, right order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarrierByDirection {
    /// Barrier above.
    pub up: BarrierInfo,
    /// Barrier below.
    pub down: BarrierInfo,
    /// Barrier to the left.
    pub left: BarrierInfo,
    /// Barrier to the right.
    pub right: BarrierInfo,
}

impl BarrierByDirection {
    /// Barrier in one direction.
    pub fn get(&self, direction: Direction) -> BarrierInfo {
        match direction {
            Direction::Up => self.up,
            Direction::Down => self.down,
            Direction::Left => self.left,
            Direction::Right => self.right,
        }
    }
}

/// Forward distance and perpendicular offset to a target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForwardInfo {
    /// Distance along the direction; negative means the target is behind.
    pub length: f64,
    /// Perpendicular distance to the target's line.
    pub offset: f64,
}

/// Position of an object relative to a subject, both top-left corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativePosition {
    /// Horizontal difference `object.x - subject.x`.
    pub dx: f64,
    /// Vertical difference `object.y - subject.y`.
    pub dy: f64,
    /// Absolute horizontal difference.
    pub absdx: f64,
    /// Absolute vertical difference.
    pub absdy: f64,
}

impl RelativePosition {
    /// Computes the relative position of two points.
    pub fn new(subject: Point, object: Point) -> Self {
        let dx = object.x - subject.x;
        let dy = object.y - subject.y;
        Self {
            dx,
            dy,
            absdx: dx.abs(),
            absdy: dy.abs(),
        }
    }

    /// Dominant direction towards the object; ties go vertical, zero is up.
    pub fn primary_direction(&self) -> Direction {
        if self.absdx > self.absdy {
            if self.dx > 0.0 {
                Direction::Right
            } else {
                Direction::Left
            }
        } else if self.dy > 0.0 {
            Direction::Down
        } else {
            Direction::Up
        }
    }

    /// Forward distance and perpendicular offset along a direction.
    pub fn forward_info(&self, direction: Direction) -> ForwardInfo {
        match direction {
            Direction::Left => ForwardInfo {
                length: -self.dx,
                offset: self.absdy,
            },
            Direction::Right => ForwardInfo {
                length: self.dx,
                offset: self.absdy,
            },
            Direction::Up => ForwardInfo {
                length: -self.dy,
                offset: self.absdx,
            },
            Direction::Down => ForwardInfo {
                length: self.dy,
                offset: self.absdx,
            },
        }
    }
}

/// Fire probability when the eagle is ahead at a given distance.
pub fn eagle_threshold(length: f64) -> f64 {
    if length < 0.0 {
        0.1
    } else if length <= 6.0 * BLOCK_SIZE {
        0.6
    } else {
        0.0
    }
}

/// Fire probability when a player tank is ahead at a given distance.
pub fn player_tank_threshold(length: f64) -> f64 {
    if length < 0.0 {
        0.1
    } else if length <= 6.0 * BLOCK_SIZE {
        0.5
    } else {
        0.0
    }
}

/// Fire probability against a destroyable barrier at a given distance.
pub fn destroyable_threshold(length: f64) -> f64 {
    0.6 - length / 300.0
}

/// Baseline fire probability when nothing is targeted.
pub fn idle_threshold() -> f64 {
    0.05
}

/// Environment snapshot of one bot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TankEnv {
    /// Position of the eagle, when the stage has one.
    pub eagle: Option<RelativePosition>,
    /// Position of the nearest alive player tank.
    pub nearest_player: Option<RelativePosition>,
    /// Nearest barrier in every direction.
    pub barrier: BarrierByDirection,
}

/// The tank rectangle shrunk by 0.16 px per side and moved along an axis.
fn moved_tank_rect(tank: &Tank, axis: Axis, amount: f64) -> Rect {
    let shrink = 0.16;
    let mut rect = Rect::new(
        tank.x + shrink,
        tank.y + shrink,
        TANK_SIZE - 2.0 * shrink,
        TANK_SIZE - 2.0 * shrink,
    );
    match axis {
        Axis::X => rect.x += amount,
        Axis::Y => rect.y += amount,
    }
    rect
}

/// Quantized distance from a tank to the first colliding cell ahead.
///
/// Samples the shrunk tank rectangle in `size` px increments for at most 63
/// steps. Leaving the field or never colliding returns infinity; a hit
/// returns the distance one sample before the obstacle.
pub fn ahead_length(
    tank: &Tank,
    direction: Direction,
    size: f64,
    has_cell: impl Fn(Rect) -> bool,
) -> f64 {
    let (axis, sign) = get_direction_info(direction);
    for step in 1..64 {
        let rect = moved_tank_rect(tank, axis, f64::from(sign) * step as f64 * size);
        if rect.x + rect.width <= 0.0
            || rect.x >= FIELD_SIZE
            || rect.y + rect.height <= 0.0
            || rect.y >= FIELD_SIZE
        {
            return f64::INFINITY;
        }
        if has_cell(rect) {
            return (step - 1) as f64 * size;
        }
    }
    f64::INFINITY
}

/// Nearest barrier in one direction, classified by kind.
///
/// Brick is sampled every 4 px, steel every 8 px and river every 16 px with
/// threshold -0.02. With nothing ahead the distance to the field border is
/// returned. Ties favor steel over river and brick, and river over brick.
pub fn look_ahead(terrain: &TerrainMap, tank: &Tank, direction: Direction) -> BarrierInfo {
    let brick_length = ahead_length(tank, direction, BRICK_SIZE, |rect| {
        !terrain.brick_indices_in(rect).is_empty()
    });
    let steel_length = ahead_length(tank, direction, STEEL_SIZE, |rect| {
        !terrain.steel_indices_in(rect).is_empty()
    });
    let river_length = ahead_length(tank, direction, RIVER_SIZE, |rect| {
        terrain.collide_river(rect, -0.02)
    });

    if brick_length.is_infinite() && steel_length.is_infinite() && river_length.is_infinite() {
        let border = match direction {
            Direction::Up => tank.y,
            Direction::Down => FIELD_SIZE - tank.y - TANK_SIZE,
            Direction::Left => tank.x,
            Direction::Right => FIELD_SIZE - tank.x - TANK_SIZE,
        };
        return BarrierInfo {
            kind: BarrierType::Border,
            length: border,
        };
    }
    if steel_length <= brick_length && steel_length <= river_length {
        BarrierInfo {
            kind: BarrierType::Steel,
            length: steel_length,
        }
    } else if river_length <= brick_length {
        BarrierInfo {
            kind: BarrierType::River,
            length: river_length,
        }
    } else {
        BarrierInfo {
            kind: BarrierType::Brick,
            length: brick_length,
        }
    }
}

/// Collects the eagle and nearest-player relative positions plus the four
/// barriers of a bot.
///
/// The nearest player is the alive player-side tank with the smallest
/// Manhattan distance on top-left coordinates; strict comparison keeps the
/// first tank in array order on ties.
pub fn get_env(terrain: &TerrainMap, tanks: &[Tank], tank: &Tank) -> TankEnv {
    let eagle = terrain.eagle().map(|eagle| {
        RelativePosition::new(
            Point {
                x: tank.x,
                y: tank.y,
            },
            eagle,
        )
    });

    let mut nearest: Option<&Tank> = None;
    let mut min_distance = f64::INFINITY;
    for candidate in tanks {
        if candidate.side == TankSide::Player && candidate.alive {
            let distance = (candidate.x - tank.x).abs() + (candidate.y - tank.y).abs();
            if distance < min_distance {
                min_distance = distance;
                nearest = Some(candidate);
            }
        }
    }
    let nearest_player = nearest.map(|nearest| {
        RelativePosition::new(
            Point {
                x: tank.x,
                y: tank.y,
            },
            Point {
                x: nearest.x,
                y: nearest.y,
            },
        )
    });

    TankEnv {
        eagle,
        nearest_player,
        barrier: BarrierByDirection {
            up: look_ahead(terrain, tank, Direction::Up),
            down: look_ahead(terrain, tank, Direction::Down),
            left: look_ahead(terrain, tank, Direction::Left),
            right: look_ahead(terrain, tank, Direction::Right),
        },
    }
}

/// Probabilistic fire decision.
///
/// Draws exactly one random number and returns true on the first matching
/// rule: destroyable brick ahead, eagle roughly ahead, player roughly ahead,
/// or the idle chance.
pub fn determine_fire(tank: &Tank, env: &TankEnv, random: &mut dyn FnMut() -> f64) -> bool {
    let value = random();
    let ahead = env.barrier.get(tank.direction);

    if ahead.kind == BarrierType::Brick && value < destroyable_threshold(ahead.length) {
        return true;
    }
    if let Some(eagle) = env.eagle {
        let info = eagle.forward_info(tank.direction);
        if info.offset <= 8.0 && value < eagle_threshold(info.length) {
            return true;
        }
    }
    if let Some(player) = env.nearest_player {
        let info = player.forward_info(tank.direction);
        if info.offset <= 8.0 && value < player_tank_threshold(info.length) {
            return true;
        }
    }
    value < idle_threshold()
}

#[cfg(test)]
#[path = "../../tests/unit/ai/env.rs"]
mod tests;
