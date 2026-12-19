//! Firing lanes: corridor geometry and line-of-fire scans.

use crate::constants::{BLOCK_SIZE, BRICK_SIZE, FIELD_SIZE, TANK_SIZE};
use crate::entities::Tank;
use crate::map::TerrainMap;
use crate::physics::geometry::{get_direction_info, test_collide, Axis};
use crate::physics::rect::Rect;
use crate::types::{Direction, Point, TankSide};

/// Extra corridor width used for friendly tanks and the eagle: firing is
/// withheld when it might hit them.
pub const FRIENDLY_MARGIN: f64 = 2.0;
/// Distance from the tank side to the bullet center line.
pub const BULLET_OFFSET: f64 = 6.0;
/// Bullet width in pixels.
pub const BULLET_WIDTH: f64 = 3.0;
/// Epsilon guard that keeps lanes from touching the tank itself.
pub const EPSILON: f64 = 0.01;

/// What stops a bullet first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneHitKind {
    /// Enemy bot tank.
    Bot,
    /// Friendly player tank.
    Player,
    /// The eagle.
    Eagle,
    /// Steel block.
    Steel,
    /// Field border.
    Edge,
}

/// The first obstacle of a lane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneHit {
    /// What kind of obstacle it is.
    pub kind: LaneHitKind,
    /// Distance from the tank's front edge in pixels.
    pub distance: f64,
}

/// Result of a full line-of-fire scan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneScan {
    /// First thing that stops the bullet.
    pub hit: LaneHit,
    /// Brick layers crossed before the hit.
    pub bricks: u32,
}

/// Corridor of a bullet fired in a direction.
///
/// Covers `[from, to]` pixels in front of the tank's top-left `pos`, widened
/// by `margin` on both sides of the 3 px bullet. The 0.01 px insets keep the
/// corridor from touching the tank itself.
pub fn lane_rect(pos: Point, direction: Direction, from: f64, to: f64, margin: f64) -> Rect {
    let across = BULLET_OFFSET - margin;
    let width = BULLET_WIDTH + 2.0 * margin;
    let length = to - from - 2.0 * EPSILON;
    match direction {
        Direction::Up => Rect::new(pos.x + across, pos.y - to + EPSILON, width, length),
        Direction::Down => Rect::new(
            pos.x + across,
            pos.y + TANK_SIZE + from + EPSILON,
            width,
            length,
        ),
        Direction::Left => Rect::new(pos.x - to + EPSILON, pos.y + across, length, width),
        Direction::Right => Rect::new(
            pos.x + TANK_SIZE + from + EPSILON,
            pos.y + across,
            length,
            width,
        ),
    }
}

/// Signed distance from the tank's front edge to the near edge of a rect.
fn distance_to(pos: Point, direction: Direction, rect: Rect) -> f64 {
    match direction {
        Direction::Up => pos.y - (rect.y + rect.height),
        Direction::Down => rect.y - (pos.y + TANK_SIZE),
        Direction::Left => pos.x - (rect.x + rect.width),
        Direction::Right => rect.x - (pos.x + TANK_SIZE),
    }
}

/// Distance from the tank to the field border in a direction.
fn edge_distance(pos: Point, direction: Direction) -> f64 {
    match direction {
        Direction::Up => pos.y,
        Direction::Down => FIELD_SIZE - pos.y - TANK_SIZE,
        Direction::Left => pos.x,
        Direction::Right => FIELD_SIZE - pos.x - TANK_SIZE,
    }
}

/// 32x32 rectangle around the eagle: the 16 px eagle plus its 8 px wall ring.
pub fn eagle_guard(terrain: &TerrainMap) -> Option<Rect> {
    terrain.eagle().map(|eagle| {
        let ring = BLOCK_SIZE / 2.0;
        Rect::new(
            eagle.x - ring,
            eagle.y - ring,
            BLOCK_SIZE + 2.0 * ring,
            BLOCK_SIZE + 2.0 * ring,
        )
    })
}

/// Whether a shot from `pos` would immediately hit brick that is not part of
/// the eagle's outer wall.
pub fn brick_in_front(terrain: &TerrainMap, pos: Point, direction: Direction) -> bool {
    let rect = lane_rect(pos, direction, 0.0, BRICK_SIZE, 0.0);
    if terrain.brick_indices_in(rect).is_empty() {
        return false;
    }
    match eagle_guard(terrain) {
        None => true,
        Some(guard) => !test_collide(guard, rect, -EPSILON),
    }
}

/// Forward corridor a bullet can fly through, up to the first brick or steel.
///
/// `None` when the lane is immediately blocked or there is no room.
pub fn open_lane(terrain: &TerrainMap, pos: Point, direction: Direction, max: f64) -> Option<Rect> {
    let limit = max.min(edge_distance(pos, direction));
    let mut to = 0.0;
    while to < limit {
        let next = (to + BRICK_SIZE).min(limit);
        let rect = lane_rect(pos, direction, to, next, 0.0);
        if !terrain.steel_indices_in(rect).is_empty() || !terrain.brick_indices_in(rect).is_empty()
        {
            break;
        }
        to = next;
    }
    if to > 0.0 {
        Some(lane_rect(pos, direction, 0.0, to, 0.0))
    } else {
        None
    }
}

/// Whether the tank should stop and shoot the brick right ahead.
///
/// True when moving 1 px forward would collide with brick and a shot would
/// actually hit it (it is not eagle-wall brick).
pub fn should_dig(terrain: &TerrainMap, tank: &Tank) -> bool {
    let (axis, sign) = get_direction_info(tank.direction);
    let mut rect = tank.rect();
    match axis {
        Axis::X => rect.x += f64::from(sign),
        Axis::Y => rect.y += f64::from(sign),
    }
    terrain.collide_brick(rect, -EPSILON)
        && brick_in_front(
            terrain,
            Point {
                x: tank.x,
                y: tank.y,
            },
            tank.direction,
        )
}

/// Considers one candidate rect against the current hit.
fn consider(
    hit: &mut LaneHit,
    pos: Point,
    direction: Direction,
    kind: LaneHitKind,
    rect: Rect,
    margin: f64,
) {
    let lane = lane_rect(pos, direction, 0.0, hit.distance, margin);
    if hit.distance > 0.0 && test_collide(lane, rect, -EPSILON) {
        let distance = distance_to(pos, direction, rect).max(0.0);
        if distance < hit.distance {
            *hit = LaneHit { kind, distance };
        }
    }
}

/// Scans what a bullet fired from `pos` would meet first.
///
/// Alive tanks other than the shooter are considered in array order, friendly
/// ones with the widened corridor, then the eagle. Terrain is then scanned in
/// 4 px slices: steel stops the scan, brick in the eagle ring counts as the
/// eagle, and other brick layers are counted. The shooter is excluded by id.
pub fn scan_lane(
    terrain: &TerrainMap,
    tanks: &[Tank],
    shooter: Option<&Tank>,
    pos: Point,
    direction: Direction,
) -> LaneScan {
    let shooter_id = shooter.map(|tank| tank.id);
    let mut hit = LaneHit {
        kind: LaneHitKind::Edge,
        distance: edge_distance(pos, direction),
    };

    for tank in tanks {
        if Some(tank.id) == shooter_id || !tank.alive {
            continue;
        }
        let friendly = tank.side == TankSide::Player;
        consider(
            &mut hit,
            pos,
            direction,
            if friendly {
                LaneHitKind::Player
            } else {
                LaneHitKind::Bot
            },
            tank.rect(),
            if friendly { FRIENDLY_MARGIN } else { 0.0 },
        );
    }

    if let Some(eagle) = terrain.eagle() {
        consider(
            &mut hit,
            pos,
            direction,
            LaneHitKind::Eagle,
            Rect::new(eagle.x, eagle.y, BLOCK_SIZE, BLOCK_SIZE),
            FRIENDLY_MARGIN,
        );
    }

    let guard = eagle_guard(terrain);
    let mut bricks = 0;
    let mut from = 0.0;
    while from < hit.distance {
        let rect = lane_rect(
            pos,
            direction,
            from,
            (from + BRICK_SIZE).min(hit.distance),
            0.0,
        );
        if !terrain.steel_indices_in(rect).is_empty() {
            return LaneScan {
                hit: LaneHit {
                    kind: LaneHitKind::Steel,
                    distance: from,
                },
                bricks,
            };
        }
        if !terrain.brick_indices_in(rect).is_empty() {
            if guard.is_some_and(|guard| test_collide(guard, rect, -EPSILON)) {
                return LaneScan {
                    hit: LaneHit {
                        kind: LaneHitKind::Eagle,
                        distance: from,
                    },
                    bricks,
                };
            }
            bricks += 1;
        }
        from += BRICK_SIZE;
    }

    LaneScan { hit, bricks }
}

#[cfg(test)]
#[path = "../../tests/unit/ai/lane.rs"]
mod tests;
