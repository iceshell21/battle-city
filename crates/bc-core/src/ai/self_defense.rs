//! Self-defense helpers: incoming bullets, aim lanes and sidesteps.

use crate::constants::{BLOCK_SIZE, BULLET_SIZE, FIELD_SIZE, TANK_SIZE};
use crate::entities::{Bullet, Tank};
use crate::map::TerrainMap;
use crate::physics::geometry::{
    ceil8, floor8, get_direction_info, is_perpendicular, round8, test_collide, Axis,
};
use crate::physics::rect::Rect;
use crate::types::{Direction, Input, Point, TankSide};
use crate::values::{bullet_limit, move_speed};

use super::context::AIContext;
use super::lane::{open_lane, BULLET_OFFSET};
use super::spots::{spot_to_tank_pos, N};

/// Only bullets arriving within this many milliseconds are handled.
pub const THREAT_HORIZON: f64 = 600.0;
/// Distance within which a bot fires at a player tank, in pixels.
pub const AIM_RANGE: f64 = 6.0 * BLOCK_SIZE;
/// Duel distance against a multi-hit-point bot, in pixels.
pub const DUEL_RANGE: f64 = 3.0 * BLOCK_SIZE;
/// Distance for crossing a close bot's aim line, in pixels.
pub const CROSS_RANGE: f64 = 3.0 * BLOCK_SIZE;
/// Cost of one spot exposed to one bot hit point.
pub const EXPOSURE_COST: f64 = 1.0;
/// Epsilon guard for overlap tests.
pub const EPS: f64 = 0.01;

/// Direction check order.
pub const DIRECTIONS: [Direction; 4] = [
    Direction::Up,
    Direction::Down,
    Direction::Left,
    Direction::Right,
];

/// The reverse of a direction.
pub const fn opposite(direction: Direction) -> Direction {
    match direction {
        Direction::Up => Direction::Down,
        Direction::Down => Direction::Up,
        Direction::Left => Direction::Right,
        Direction::Right => Direction::Left,
    }
}

/// One self-defense decision.
///
/// [`Hold`](Self::Hold) means staying in place this tick, [`Move`](Self::Move)
/// carries a movement intent, and `None` at a call site means no opinion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DefenseAction {
    /// Stay in place this tick.
    Hold,
    /// Perform this movement intent.
    Move(Input),
}

/// How [`sidestep`] picks the lateral target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidestepMode {
    /// Line the tank up with the bot's muzzle.
    Align,
    /// Move the whole tank out of the bot's bullet lane.
    Out,
}

/// Coordinate of a point along an axis.
fn point_axis(point: Point, axis: Axis) -> f64 {
    match axis {
        Axis::X => point.x,
        Axis::Y => point.y,
    }
}

/// Writes one coordinate of a point.
fn set_point_axis(point: &mut Point, axis: Axis, value: f64) {
    match axis {
        Axis::X => point.x = value,
        Axis::Y => point.y = value,
    }
}

/// Coordinate of a tank along an axis.
fn tank_axis(tank: &Tank, axis: Axis) -> f64 {
    match axis {
        Axis::X => tank.x,
        Axis::Y => tank.y,
    }
}

/// Coordinate of a bullet along an axis.
fn bullet_axis(bullet: &Bullet, axis: Axis) -> f64 {
    match axis {
        Axis::X => bullet.x,
        Axis::Y => bullet.y,
    }
}

/// The cross axis of a travel axis.
fn cross_axis(axis: Axis) -> Axis {
    match axis {
        Axis::X => Axis::Y,
        Axis::Y => Axis::X,
    }
}

/// 16x16 tank rectangle at a top-left position.
fn tank_rect_at(pos: Point) -> Rect {
    Rect::new(pos.x, pos.y, TANK_SIZE, TANK_SIZE)
}

/// Whether brick or steel lies between a bullet and the tank along its path.
///
/// Builds the rectangle swept between `from` and `to` on the bullet's travel
/// axis, 3 px thick on the other axis at the bullet's cross coordinate. River
/// does not shield: bullets fly over it.
pub fn shielded(terrain: &TerrainMap, bullet: &Bullet, from: f64, to: f64) -> bool {
    let (axis, _) = get_direction_info(bullet.direction);
    let between = match axis {
        Axis::X => Rect::new(from, bullet.y, to - from, BULLET_SIZE),
        Axis::Y => Rect::new(bullet.x, from, BULLET_SIZE, to - from),
    };
    terrain.collide_brick(between, -EPS) || terrain.collide_steel(between, -EPS)
}

/// The earliest bot bullet that will hit the tank.
///
/// Bullets are considered in array order; a bullet must overlap the tank on
/// the cross axis (touching edges do not count), arrive within
/// [`THREAT_HORIZON`] and win strictly on time, so earlier bullets keep ties.
/// Bullets shielded by brick or steel are ignored.
pub fn incoming_bullet<'a>(tank: &Tank, context: &'a AIContext<'_>) -> Option<&'a Bullet> {
    let mut first: Option<&Bullet> = None;
    let mut first_time = f64::INFINITY;
    for bullet in context.bullets {
        if bullet.dead || bullet.side != TankSide::Bot {
            continue;
        }
        let (axis, delta) = get_direction_info(bullet.direction);
        let cross = cross_axis(axis);
        let bullet_cross = bullet_axis(bullet, cross);
        let tank_cross = tank_axis(tank, cross);
        if bullet_cross + BULLET_SIZE <= tank_cross || bullet_cross >= tank_cross + TANK_SIZE {
            continue;
        }
        let (lo, hi) = if delta > 0 {
            (
                bullet_axis(bullet, axis) + BULLET_SIZE,
                tank_axis(tank, axis),
            )
        } else {
            (tank_axis(tank, axis) + TANK_SIZE, bullet_axis(bullet, axis))
        };
        let time = (hi - lo) / bullet.speed;
        if hi < lo || time > THREAT_HORIZON || time >= first_time {
            continue;
        }
        if shielded(context.terrain, bullet, lo, hi) {
            continue;
        }
        first = Some(bullet);
        first_time = time;
    }
    first
}

/// Turns to shoot down an incoming bullet when the muzzle can meet it.
///
/// The tank must be able to face the bullet head-on, be ready (no cooldown and
/// fewer live bullets than its limit) and have its muzzle within 3 px of the
/// bullet's line. On a perpendicular turn the driver snaps the position, so
/// the reserved `rx/ry` coordinate is used. Returns [`DefenseAction::Hold`]
/// when already facing (hold and fire), a turn when one is needed, or `None`
/// when this bullet cannot be countered.
pub fn counter_fire(
    tank: &Tank,
    context: &AIContext<'_>,
    bullet: &Bullet,
) -> Option<DefenseAction> {
    let (axis, _) = get_direction_info(bullet.direction);
    let cross = cross_axis(axis);
    let face = opposite(bullet.direction);
    let after = if is_perpendicular(face, tank.direction) {
        Point {
            x: tank.rx,
            y: tank.ry,
        }
    } else {
        Point {
            x: tank.x,
            y: tank.y,
        }
    };
    let own = context
        .bullets
        .iter()
        .filter(|other| other.tank_id == tank.id && !other.dead)
        .count();
    let ready = tank.cooldown <= 0.0 && own < bullet_limit(tank.stats()) as usize;
    if !ready
        || (bullet_axis(bullet, cross) - (point_axis(after, cross) + BULLET_OFFSET)).abs()
            >= BULLET_SIZE
    {
        return None;
    }
    let action = if tank.direction == face {
        DefenseAction::Hold
    } else {
        DefenseAction::Move(Input::Turn { direction: face })
    };
    tracing::trace!(?action, "counter fire decided");
    Some(action)
}

/// Whether walking forward would cross a bot bullet's lane while it passes.
///
/// For every live bot bullet perpendicular to the tank's movement axis it
/// compares the time window in which the bullet sweeps the tank's span with
/// the window in which the tank enters and leaves the bullet's lane. Bullets
/// already in the lane are left to [`incoming_bullet`], and shielded pairs are
/// ignored.
pub fn steps_into_bullet(tank: &Tank, context: &AIContext<'_>) -> bool {
    let (move_axis, sign) = get_direction_info(tank.direction);
    let speed = move_speed(tank.stats());
    for bullet in context.bullets {
        if bullet.dead || bullet.side != TankSide::Bot {
            continue;
        }
        let (axis, delta) = get_direction_info(bullet.direction);
        if axis == move_axis {
            continue;
        }
        let gap = if delta > 0 {
            tank_axis(tank, axis) - (bullet_axis(bullet, axis) + BULLET_SIZE)
        } else {
            bullet_axis(bullet, axis) - (tank_axis(tank, axis) + TANK_SIZE)
        };
        let leave = (gap + TANK_SIZE + BULLET_SIZE) / bullet.speed;
        let arrive = (gap / bullet.speed).max(0.0);
        if leave < 0.0 || arrive > THREAT_HORIZON {
            continue;
        }
        let lane = bullet_axis(bullet, move_axis);
        let coord = tank_axis(tank, move_axis);
        let enter = (if sign > 0 {
            lane - TANK_SIZE - coord
        } else {
            coord - lane - BULLET_SIZE
        }) / speed;
        let exit = (if sign > 0 {
            lane + BULLET_SIZE - coord
        } else {
            coord + TANK_SIZE - lane
        }) / speed;
        if enter <= 0.0 || exit <= 0.0 || enter >= leave || arrive >= exit {
            continue;
        }
        let (lo, hi) = if delta > 0 {
            (bullet_axis(bullet, axis), tank_axis(tank, axis) + TANK_SIZE)
        } else {
            (tank_axis(tank, axis), bullet_axis(bullet, axis))
        };
        if shielded(context.terrain, bullet, lo, hi) {
            continue;
        }
        return true;
    }
    false
}

/// A bot's forward firing lane, up to the first brick or steel.
///
/// Dead or frozen bots cannot fire and yield `None`.
pub fn aim_lane(context: &AIContext<'_>, bot: &Tank, range: f64) -> Option<Rect> {
    if !bot.alive || bot.frozen_timeout > 0.0 {
        return None;
    }
    open_lane(
        context.terrain,
        Point { x: bot.x, y: bot.y },
        bot.direction,
        range,
    )
}

/// Per-spot danger from bot aim lines.
///
/// Every bot contributes [`EXPOSURE_COST`] times its remaining hit points to
/// each of the 676 spots whose tank rectangle overlaps its aim lane of
/// [`AIM_RANGE`]. Dead and frozen bots contribute nothing, and non-passable
/// spots still receive costs.
pub fn exposure_costs(context: &AIContext<'_>) -> Vec<f64> {
    let mut costs = vec![0.0; N * N];
    for tank in context.tanks {
        let lane = if tank.side == TankSide::Bot {
            aim_lane(context, tank, AIM_RANGE)
        } else {
            None
        };
        let Some(lane) = lane else {
            continue;
        };
        for (t, cost) in costs.iter_mut().enumerate() {
            if test_collide(lane, tank_rect_at(spot_to_tank_pos(t)), -EPS) {
                *cost += EXPOSURE_COST * f64::from(tank.hp);
            }
        }
    }
    tracing::debug!(
        exposed = costs.iter().filter(|cost| **cost > 0.0).count(),
        "exposure costs computed"
    );
    costs
}

/// Positioning decision when a bot is aiming at the tank.
///
/// A multi-hit-point bot that is too close is first escaped sideways; if that
/// has no opinion, the first bot within [`AIM_RANGE`] whose muzzle is
/// misaligned by at least a bullet width (both can hit but bullets cannot
/// cancel) triggers an aligning sidestep. `None` means no adjustment.
pub fn avoid_aim(tank: &Tank, context: &AIContext<'_>) -> Option<DefenseAction> {
    let bots: Vec<&Tank> = context
        .tanks
        .iter()
        .filter(|other| other.side == TankSide::Bot)
        .collect();
    let covers =
        |lane: Option<Rect>| lane.is_some_and(|lane| test_collide(lane, tank.rect(), -EPS));
    if let Some(close) = bots
        .iter()
        .copied()
        .find(|bot| bot.hp > 1 && covers(aim_lane(context, bot, DUEL_RANGE)))
    {
        if let Some(action) = sidestep(tank, context, close, SidestepMode::Out) {
            return Some(action);
        }
    }
    let misaligned = bots.iter().copied().find(|bot| {
        let cross = cross_axis(get_direction_info(bot.direction).0);
        covers(aim_lane(context, bot, AIM_RANGE))
            && (tank_axis(bot, cross) - tank_axis(tank, cross)).abs() >= BULLET_SIZE
    });
    misaligned.and_then(|bot| sidestep(tank, context, bot, SidestepMode::Align))
}

/// Whether a lateral shift is physically possible.
///
/// Extends the tank rectangle at `pos` by `amount` along `cross` (adjusting
/// the origin for negative shifts) and rejects it when it leaves the field or
/// hits brick, steel, river, the eagle or another alive tank. The own tank is
/// excluded by id.
pub fn can_shift(
    tank: &Tank,
    context: &AIContext<'_>,
    pos: Point,
    cross: Axis,
    amount: f64,
) -> bool {
    let mut swept = tank_rect_at(pos);
    match cross {
        Axis::X => {
            swept.width += amount.abs();
            if amount < 0.0 {
                swept.x += amount;
            }
        }
        Axis::Y => {
            swept.height += amount.abs();
            if amount < 0.0 {
                swept.y += amount;
            }
        }
    }
    if swept.x < 0.0
        || swept.y < 0.0
        || swept.x + swept.width > FIELD_SIZE
        || swept.y + swept.height > FIELD_SIZE
    {
        return false;
    }
    if context.terrain.collide_brick(swept, -EPS)
        || context.terrain.collide_steel(swept, -EPS)
        || context.terrain.collide_river(swept, -EPS)
        || context
            .terrain
            .eagle()
            .is_some_and(|eagle| test_collide(tank_rect_at(eagle), swept, -EPS))
    {
        return false;
    }
    !context
        .tanks
        .iter()
        .any(|other| other.id != tank.id && other.alive && test_collide(other.rect(), swept, -EPS))
}

/// Chooses a lateral move to align with or escape a bot's lane.
///
/// The candidate directions are the two on the axis perpendicular to the
/// bot's direction, in [`DIRECTIONS`] order. On a perpendicular move the
/// driver snaps, so `rx/ry` is used. Aligning shifts by the coordinate
/// difference; escaping rounds to 8 px so the next snap cannot drag the tank
/// back into the lane. Cost is the shift plus one for a turn; the first
/// direction wins ties and `can_shift` gates positive shifts. `None` when no
/// candidate remains, otherwise a turn, a forward with the shift as maximum
/// distance, or [`DefenseAction::Hold`] for a zero shift.
pub fn sidestep(
    tank: &Tank,
    context: &AIContext<'_>,
    bot: &Tank,
    mode: SidestepMode,
) -> Option<DefenseAction> {
    let cross = cross_axis(get_direction_info(bot.direction).0);
    let mut best: Option<(Direction, f64, f64)> = None;
    for direction in DIRECTIONS {
        let (axis, sign) = get_direction_info(direction);
        if axis != cross {
            continue;
        }
        let pos = if is_perpendicular(direction, tank.direction) {
            Point {
                x: tank.rx,
                y: tank.ry,
            }
        } else {
            Point {
                x: tank.x,
                y: tank.y,
            }
        };
        let shift = match mode {
            SidestepMode::Align => {
                (tank_axis(bot, cross) - point_axis(pos, cross)) * f64::from(sign)
            }
            SidestepMode::Out => {
                if sign > 0 {
                    ceil8(tank_axis(bot, cross) + BULLET_OFFSET + BULLET_SIZE)
                        - point_axis(pos, cross)
                } else {
                    point_axis(pos, cross)
                        - floor8(tank_axis(bot, cross) + BULLET_OFFSET - TANK_SIZE)
                }
            }
        };
        if shift < 0.0 || (mode == SidestepMode::Out && shift == 0.0) {
            continue;
        }
        let cost = shift
            + if direction == tank.direction {
                0.0
            } else {
                1.0
            };
        if best.is_some_and(|(_, _, best_cost)| cost >= best_cost) {
            continue;
        }
        if shift > 0.0 && !can_shift(tank, context, pos, cross, f64::from(sign) * shift) {
            continue;
        }
        best = Some((direction, shift, cost));
    }
    let (direction, shift, _) = best?;
    let action = if tank.direction != direction {
        DefenseAction::Move(Input::Turn { direction })
    } else if shift > 0.0 {
        DefenseAction::Move(Input::Forward {
            max_distance: Some(shift),
        })
    } else {
        DefenseAction::Hold
    };
    tracing::trace!(?action, ?mode, "sidestep decided");
    Some(action)
}

/// Whether the bot can shoot right now: no cooldown and no live bullet.
pub fn can_fire(bot: &Tank, context: &AIContext<'_>) -> bool {
    bot.cooldown <= 0.0
        && !context
            .bullets
            .iter()
            .any(|bullet| bullet.tank_id == bot.id && !bullet.dead)
}

/// Waits before crossing a bot's aim line.
///
/// Collects the [`CROSS_RANGE`] lanes of bots that can fire and do not
/// already contain the tank. When the swept rectangle to the next 8 px grid
/// point touches none of them, returns `None` (go ahead). On a grid point it
/// returns [`DefenseAction::Hold`]. Otherwise it tries the two neighbouring
/// grid points, first in the facing direction: it returns a forward for the
/// first usable target, a turn to the opposite direction for the second, and
/// [`DefenseAction::Hold`] when neither works.
pub fn hold_before_aim(
    tank: &Tank,
    context: &AIContext<'_>,
    direction: Direction,
) -> Option<DefenseAction> {
    let now = tank.rect();
    let mut lanes = Vec::new();
    for bot in context.tanks {
        if bot.side != TankSide::Bot || !can_fire(bot, context) {
            continue;
        }
        if let Some(lane) = aim_lane(context, bot, CROSS_RANGE) {
            if !test_collide(lane, now, -EPS) {
                lanes.push(lane);
            }
        }
    }
    let in_lane = |rect: Rect| lanes.iter().any(|lane| test_collide(*lane, rect, -EPS));
    let from = if is_perpendicular(direction, tank.direction) {
        Point {
            x: tank.rx,
            y: tank.ry,
        }
    } else {
        Point {
            x: tank.x,
            y: tank.y,
        }
    };
    let (axis, sign) = get_direction_info(direction);
    let from_axis = point_axis(from, axis);
    let next = if sign > 0 {
        floor8(from_axis) + 8.0
    } else {
        ceil8(from_axis) - 8.0
    };
    let mut swept = tank_rect_at(from);
    let extent = (next - from_axis).abs();
    match axis {
        Axis::X => swept.width += extent,
        Axis::Y => swept.height += extent,
    }
    if sign < 0 {
        match axis {
            Axis::X => swept.x = next,
            Axis::Y => swept.y = next,
        }
    }
    if !in_lane(swept) {
        return None;
    }

    let (own, facing) = get_direction_info(tank.direction);
    let coord = tank_axis(tank, own);
    if (coord - round8(coord)).abs() < EPS {
        return Some(DefenseAction::Hold);
    }
    let targets = if facing > 0 {
        [ceil8(coord), floor8(coord)]
    } else {
        [floor8(coord), ceil8(coord)]
    };
    for (index, target) in targets.iter().enumerate() {
        let mut pos = Point {
            x: tank.x,
            y: tank.y,
        };
        set_point_axis(&mut pos, own, *target);
        if in_lane(tank_rect_at(pos))
            || !can_shift(
                tank,
                context,
                Point {
                    x: tank.x,
                    y: tank.y,
                },
                own,
                target - coord,
            )
        {
            continue;
        }
        let action = if index == 0 {
            DefenseAction::Move(Input::Forward {
                max_distance: Some((target - coord).abs()),
            })
        } else {
            DefenseAction::Move(Input::Turn {
                direction: opposite(tank.direction),
            })
        };
        tracing::trace!(?action, "hold before aim decided");
        return Some(action);
    }
    Some(DefenseAction::Hold)
}

#[cfg(test)]
#[path = "../../tests/unit/ai/self_defense.rs"]
mod tests;
