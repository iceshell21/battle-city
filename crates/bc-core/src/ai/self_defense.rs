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
mod tests {
    use super::*;
    use crate::ai::spots::Spot;
    use crate::entities::BulletInit;
    use crate::rng::SeededRng;
    use crate::session::Pilot;

    struct Fixture {
        terrain: TerrainMap,
        tanks: Vec<Tank>,
        bullets: Vec<Bullet>,
        spots: Vec<Spot>,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                terrain: TerrainMap::new(),
                tanks: Vec::new(),
                bullets: Vec::new(),
                spots: (0..N * N).map(|t| Spot { t, can_pass: true }).collect(),
            }
        }

        fn run<R>(&mut self, test: impl FnOnce(&mut AIContext<'_>) -> R) -> R {
            let mut rng = SeededRng::new(1);
            let mut context = AIContext {
                terrain: &self.terrain,
                tanks: &self.tanks,
                bullets: &self.bullets,
                power_ups: &[],
                restricted_areas: Vec::new(),
                spots: &self.spots,
                random: &mut rng,
                time: 0.0,
                stage_number: 1,
                players: vec![None],
                pilots: vec![Pilot::Human],
            };
            test(&mut context)
        }
    }

    fn make_tank(id: u64, side: TankSide, x: f64, y: f64) -> Tank {
        Tank::new(id, side, x, y)
    }

    fn make_bullet(
        id: u64,
        side: TankSide,
        tank_id: u64,
        direction: Direction,
        speed: f64,
        x: f64,
        y: f64,
    ) -> Bullet {
        Bullet::new(
            id,
            BulletInit {
                side,
                tank_id,
                direction,
                speed,
                power: 1,
                x,
                y,
            },
        )
    }

    fn make_bot_bullet(id: u64, direction: Direction, speed: f64, x: f64, y: f64) -> Bullet {
        make_bullet(id, TankSide::Bot, 900, direction, speed, x, y)
    }

    #[test]
    fn test_constants_have_expected_values() {
        assert_eq!(THREAT_HORIZON, 600.0);
        assert_eq!(AIM_RANGE, 96.0);
        assert_eq!(DUEL_RANGE, 48.0);
        assert_eq!(CROSS_RANGE, 48.0);
        assert_eq!(EXPOSURE_COST, 1.0);
        assert_eq!(EPS, 0.01);
        assert_eq!(
            DIRECTIONS,
            [
                Direction::Up,
                Direction::Down,
                Direction::Left,
                Direction::Right
            ]
        );
    }

    #[test]
    fn test_opposite_reverses_every_direction() {
        assert_eq!(opposite(Direction::Up), Direction::Down);
        assert_eq!(opposite(Direction::Down), Direction::Up);
        assert_eq!(opposite(Direction::Left), Direction::Right);
        assert_eq!(opposite(Direction::Right), Direction::Left);
    }

    #[test]
    fn test_shielded_detects_brick_on_horizontal_path() {
        let mut fixture = Fixture::new();
        fixture.terrain.set_brick(5, 2, true);
        let bullet = make_bullet(1, TankSide::Player, 1, Direction::Right, 0.12, 10.0, 20.0);
        fixture.run(|context| assert!(shielded(context.terrain, &bullet, 0.0, 40.0)));
    }

    #[test]
    fn test_shielded_detects_steel_on_vertical_path() {
        let mut fixture = Fixture::new();
        fixture.terrain.set_steel(1, 2, true);
        let bullet = make_bullet(1, TankSide::Player, 1, Direction::Up, 0.12, 20.0, 40.0);
        fixture.run(|context| assert!(shielded(context.terrain, &bullet, 10.0, 50.0)));
    }

    #[test]
    fn test_shielded_ignores_river_and_empty() {
        let mut fixture = Fixture::new();
        let bullet = make_bullet(1, TankSide::Player, 1, Direction::Right, 0.12, 10.0, 20.0);
        fixture.run(|context| assert!(!shielded(context.terrain, &bullet, 0.0, 40.0)));
        fixture.terrain.set_river(1, 0, true);
        fixture.run(|context| assert!(!shielded(context.terrain, &bullet, 0.0, 40.0)));
    }

    #[test]
    fn test_incoming_bullet_none_without_bot_bullets() {
        let mut fixture = Fixture::new();
        let tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        fixture.run(|context| assert_eq!(incoming_bullet(&tank, context), None));
    }

    #[test]
    fn test_incoming_bullet_picks_earliest() {
        let mut fixture = Fixture::new();
        fixture
            .bullets
            .push(make_bot_bullet(1, Direction::Right, 0.1, 50.0, 70.0));
        fixture
            .bullets
            .push(make_bot_bullet(2, Direction::Right, 0.1, 60.0, 70.0));
        let tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        fixture.run(|context| {
            assert_eq!(
                incoming_bullet(&tank, context).map(|bullet| bullet.id),
                Some(2)
            );
        });
    }

    #[test]
    fn test_incoming_bullet_keeps_first_on_tie() {
        let mut fixture = Fixture::new();
        fixture
            .bullets
            .push(make_bot_bullet(1, Direction::Right, 0.1, 50.0, 70.0));
        fixture
            .bullets
            .push(make_bot_bullet(2, Direction::Right, 0.1, 50.0, 70.0));
        let tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        fixture.run(|context| {
            assert_eq!(
                incoming_bullet(&tank, context).map(|bullet| bullet.id),
                Some(1)
            );
        });
    }

    #[test]
    fn test_incoming_bullet_ignores_slow_bullet_beyond_horizon() {
        let mut fixture = Fixture::new();
        fixture
            .bullets
            .push(make_bot_bullet(1, Direction::Right, 0.01, 50.0, 70.0));
        let tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        fixture.run(|context| assert_eq!(incoming_bullet(&tank, context), None));
    }

    #[test]
    fn test_incoming_bullet_requires_cross_overlap() {
        let mut fixture = Fixture::new();
        fixture
            .bullets
            .push(make_bot_bullet(1, Direction::Right, 0.1, 50.0, 80.0));
        fixture
            .bullets
            .push(make_bot_bullet(2, Direction::Right, 0.1, 50.0, 61.0));
        let tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        fixture.run(|context| assert_eq!(incoming_bullet(&tank, context), None));
    }

    #[test]
    fn test_incoming_bullet_ignores_shielded() {
        let mut fixture = Fixture::new();
        fixture.terrain.set_brick(17, 20, true);
        fixture
            .bullets
            .push(make_bot_bullet(1, Direction::Right, 0.1, 50.0, 70.0));
        let tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        fixture.run(|context| assert_eq!(incoming_bullet(&tank, context), None));
    }

    #[test]
    fn test_incoming_bullet_skips_passed_player_and_dead_bullets() {
        let tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        let passed = make_bot_bullet(1, Direction::Left, 0.1, 90.0, 70.0);
        let player = make_bullet(2, TankSide::Player, 1, Direction::Right, 0.1, 50.0, 70.0);
        let mut dead = make_bot_bullet(3, Direction::Right, 0.1, 50.0, 70.0);
        dead.dead = true;
        let mut fixture = Fixture::new();
        fixture.bullets.extend([passed, player, dead]);
        fixture.run(|context| assert_eq!(incoming_bullet(&tank, context), None));
    }

    #[test]
    fn test_counter_fire_holds_when_facing_the_bullet() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        tank.direction = Direction::Up;
        let bullet = make_bot_bullet(1, Direction::Down, 0.1, 106.0, 10.0);
        fixture.run(|context| {
            assert_eq!(
                counter_fire(&tank, context, &bullet),
                Some(DefenseAction::Hold)
            );
        });
    }

    #[test]
    fn test_counter_fire_turns_using_reserved_coordinate() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        tank.direction = Direction::Left;
        tank.rx = 104.0;
        tank.ry = 64.0;
        let bullet = make_bot_bullet(1, Direction::Down, 0.1, 110.0, 10.0);
        fixture.run(|context| {
            assert_eq!(
                counter_fire(&tank, context, &bullet),
                Some(DefenseAction::Move(Input::Turn {
                    direction: Direction::Up
                }))
            );
        });
    }

    #[test]
    fn test_counter_fire_rejects_misaligned_muzzle() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        tank.direction = Direction::Up;
        let bullet = make_bot_bullet(1, Direction::Down, 0.1, 120.0, 10.0);
        fixture.run(|context| assert_eq!(counter_fire(&tank, context, &bullet), None));
    }

    #[test]
    fn test_counter_fire_requires_ready_tank() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        tank.direction = Direction::Up;
        let bullet = make_bot_bullet(1, Direction::Down, 0.1, 106.0, 10.0);
        tank.cooldown = 50.0;
        fixture.run(|context| assert_eq!(counter_fire(&tank, context, &bullet), None));
        tank.cooldown = 0.0;
        fixture.bullets.push(make_bullet(
            2,
            TankSide::Player,
            1,
            Direction::Up,
            0.12,
            0.0,
            0.0,
        ));
        fixture.run(|context| assert_eq!(counter_fire(&tank, context, &bullet), None));
    }

    #[test]
    fn test_counter_fire_ignores_dead_own_bullet() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        tank.direction = Direction::Up;
        let bullet = make_bot_bullet(1, Direction::Down, 0.1, 106.0, 10.0);
        let mut own = make_bullet(2, TankSide::Player, 1, Direction::Up, 0.12, 0.0, 0.0);
        own.dead = true;
        fixture.bullets.push(own);
        fixture.run(|context| {
            assert_eq!(
                counter_fire(&tank, context, &bullet),
                Some(DefenseAction::Hold)
            );
        });
    }

    #[test]
    fn test_steps_into_bullet_crosses_passing_bullet() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        tank.direction = Direction::Right;
        fixture
            .bullets
            .push(make_bot_bullet(1, Direction::Up, 0.12, 120.0, 120.0));
        fixture.run(|context| assert!(steps_into_bullet(&tank, context)));
    }

    #[test]
    fn test_steps_into_bullet_ignores_parallel_bullets() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        tank.direction = Direction::Right;
        fixture
            .bullets
            .push(make_bot_bullet(1, Direction::Right, 0.12, 120.0, 120.0));
        fixture.run(|context| assert!(!steps_into_bullet(&tank, context)));
    }

    #[test]
    fn test_steps_into_bullet_ignores_bullet_already_in_lane() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        tank.direction = Direction::Right;
        fixture
            .bullets
            .push(make_bot_bullet(1, Direction::Up, 0.12, 100.0, 120.0));
        fixture.run(|context| assert!(!steps_into_bullet(&tank, context)));
    }

    #[test]
    fn test_steps_into_bullet_ignores_shielded() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        tank.direction = Direction::Right;
        fixture.terrain.set_brick(16, 30, true);
        fixture
            .bullets
            .push(make_bot_bullet(1, Direction::Up, 0.12, 120.0, 120.0));
        fixture.run(|context| assert!(!steps_into_bullet(&tank, context)));
    }

    #[test]
    fn test_steps_into_bullet_ignores_bullet_beyond_horizon() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 64.0);
        tank.direction = Direction::Right;
        fixture
            .bullets
            .push(make_bot_bullet(1, Direction::Up, 0.12, 120.0, 200.0));
        fixture.run(|context| assert!(!steps_into_bullet(&tank, context)));
    }

    #[test]
    fn test_aim_lane_returns_open_corridor() {
        let mut fixture = Fixture::new();
        let mut bot = make_tank(1, TankSide::Bot, 64.0, 64.0);
        bot.direction = Direction::Right;
        fixture.run(|context| {
            let lane = aim_lane(context, &bot, AIM_RANGE).expect("open field has a lane");
            assert_eq!(lane.x, 80.01);
            assert_eq!(lane.y, 70.0);
            assert_eq!(lane.width, 95.98);
            assert_eq!(lane.height, 3.0);
        });
    }

    #[test]
    fn test_aim_lane_rejects_dead_or_frozen_bot() {
        let mut fixture = Fixture::new();
        let mut bot = make_tank(1, TankSide::Bot, 64.0, 64.0);
        bot.direction = Direction::Right;
        bot.frozen_timeout = 1.0;
        fixture.run(|context| assert_eq!(aim_lane(context, &bot, AIM_RANGE), None));
        bot.frozen_timeout = 0.0;
        bot.alive = false;
        fixture.run(|context| assert_eq!(aim_lane(context, &bot, AIM_RANGE), None));
    }

    #[test]
    fn test_aim_lane_stops_at_brick() {
        let mut fixture = Fixture::new();
        fixture.terrain.set_brick(17, 24, true);
        let mut bot = make_tank(1, TankSide::Bot, 64.0, 64.0);
        bot.direction = Direction::Right;
        fixture.run(|context| {
            let lane = aim_lane(context, &bot, AIM_RANGE).expect("brick is 16 px ahead");
            assert_eq!(lane.width, 15.98);
        });
    }

    #[test]
    fn test_exposure_costs_empty_field() {
        let mut fixture = Fixture::new();
        fixture.run(|context| {
            let costs = exposure_costs(context);
            assert_eq!(costs.len(), N * N);
            assert!(costs.iter().all(|cost| *cost == 0.0));
        });
    }

    #[test]
    fn test_exposure_costs_weights_by_bot_hp() {
        let mut fixture = Fixture::new();
        let mut bot = make_tank(1, TankSide::Bot, 64.0, 64.0);
        bot.direction = Direction::Right;
        bot.hp = 2;
        fixture.tanks.push(bot);
        fixture.run(|context| {
            let costs = exposure_costs(context);
            let inside = 9 * N + 15;
            assert_eq!(costs[inside], 2.0);
            assert_eq!(costs[9 * N + 9], 0.0);
            assert_eq!(costs.iter().filter(|cost| **cost > 0.0).count(), 39);
            assert_eq!(costs.iter().sum::<f64>(), 78.0);
        });
    }

    #[test]
    fn test_exposure_costs_accumulates_and_skips_frozen() {
        let mut fixture = Fixture::new();
        let mut first = make_tank(1, TankSide::Bot, 64.0, 64.0);
        first.direction = Direction::Right;
        first.hp = 2;
        let mut second = make_tank(2, TankSide::Bot, 64.0, 64.0);
        second.direction = Direction::Left;
        fixture.tanks.extend([first, second]);
        fixture.run(|context| assert_eq!(exposure_costs(context).iter().sum::<f64>(), 105.0));
        fixture.tanks[1].frozen_timeout = 1.0;
        fixture.run(|context| assert_eq!(exposure_costs(context).iter().sum::<f64>(), 78.0));
    }

    #[test]
    fn test_can_shift_free_space() {
        let mut fixture = Fixture::new();
        let tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        fixture.run(|context| {
            assert!(can_shift(
                &tank,
                context,
                Point { x: 100.0, y: 100.0 },
                Axis::X,
                8.0
            ));
            assert!(can_shift(
                &tank,
                context,
                Point { x: 100.0, y: 100.0 },
                Axis::X,
                -8.0
            ));
            assert!(can_shift(
                &tank,
                context,
                Point { x: 100.0, y: 100.0 },
                Axis::Y,
                8.0
            ));
        });
    }

    #[test]
    fn test_can_shift_rejects_field_bounds() {
        let mut fixture = Fixture::new();
        let tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        fixture.run(|context| {
            assert!(!can_shift(
                &tank,
                context,
                Point { x: 200.0, y: 100.0 },
                Axis::X,
                8.0
            ));
            assert!(!can_shift(
                &tank,
                context,
                Point { x: 0.0, y: 100.0 },
                Axis::X,
                -8.0
            ));
        });
    }

    #[test]
    fn test_can_shift_rejects_terrain_and_eagle() {
        let mut fixture = Fixture::new();
        let tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        fixture.terrain.set_brick(25, 26, true);
        fixture.run(|context| {
            assert!(!can_shift(
                &tank,
                context,
                Point { x: 100.0, y: 100.0 },
                Axis::X,
                8.0
            ));
        });
        let mut fixture = Fixture::new();
        fixture.terrain.set_river(6, 6, true);
        fixture.run(|context| {
            assert!(!can_shift(
                &tank,
                context,
                Point { x: 100.0, y: 100.0 },
                Axis::X,
                8.0
            ));
        });
        let mut fixture = Fixture::new();
        fixture
            .terrain
            .set_eagle(Some(Point { x: 104.0, y: 100.0 }));
        fixture.run(|context| {
            assert!(!can_shift(
                &tank,
                context,
                Point { x: 100.0, y: 100.0 },
                Axis::X,
                8.0
            ));
        });
    }

    #[test]
    fn test_can_shift_counts_only_other_alive_tanks() {
        let tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        let mut fixture = Fixture::new();
        fixture
            .tanks
            .push(make_tank(2, TankSide::Bot, 110.0, 100.0));
        fixture.run(|context| {
            assert!(!can_shift(
                &tank,
                context,
                Point { x: 100.0, y: 100.0 },
                Axis::X,
                8.0
            ));
        });
        fixture.tanks[0].alive = false;
        fixture.run(|context| {
            assert!(can_shift(
                &tank,
                context,
                Point { x: 100.0, y: 100.0 },
                Axis::X,
                8.0
            ));
        });
        let mut fixture = Fixture::new();
        fixture.tanks.push(tank.clone());
        fixture.run(|context| {
            assert!(can_shift(
                &tank,
                context,
                Point { x: 100.0, y: 100.0 },
                Axis::X,
                8.0
            ));
        });
    }

    #[test]
    fn test_sidestep_align_moves_forward() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Up;
        let mut bot = make_tank(2, TankSide::Bot, 100.0, 92.0);
        bot.direction = Direction::Right;
        fixture.run(|context| {
            assert_eq!(
                sidestep(&tank, context, &bot, SidestepMode::Align),
                Some(DefenseAction::Move(Input::Forward {
                    max_distance: Some(8.0)
                }))
            );
        });
    }

    #[test]
    fn test_sidestep_align_turns_towards_bot() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Up;
        let mut bot = make_tank(2, TankSide::Bot, 100.0, 108.0);
        bot.direction = Direction::Right;
        fixture.run(|context| {
            assert_eq!(
                sidestep(&tank, context, &bot, SidestepMode::Align),
                Some(DefenseAction::Move(Input::Turn {
                    direction: Direction::Down
                }))
            );
        });
    }

    #[test]
    fn test_sidestep_align_holds_when_aligned() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Up;
        let mut bot = make_tank(2, TankSide::Bot, 100.0, 100.0);
        bot.direction = Direction::Right;
        fixture.run(|context| {
            assert_eq!(
                sidestep(&tank, context, &bot, SidestepMode::Align),
                Some(DefenseAction::Hold)
            );
        });
    }

    #[test]
    fn test_sidestep_align_keeps_direction_order_on_tie() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Right;
        let mut bot = make_tank(2, TankSide::Bot, 100.0, 100.0);
        bot.direction = Direction::Right;
        fixture.run(|context| {
            assert_eq!(
                sidestep(&tank, context, &bot, SidestepMode::Align),
                Some(DefenseAction::Move(Input::Turn {
                    direction: Direction::Up
                }))
            );
        });
    }

    #[test]
    fn test_sidestep_out_rounds_to_grid() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Up;
        let mut bot = make_tank(2, TankSide::Bot, 100.0, 108.0);
        bot.direction = Direction::Right;
        fixture.run(|context| {
            assert_eq!(
                sidestep(&tank, context, &bot, SidestepMode::Out),
                Some(DefenseAction::Move(Input::Forward {
                    max_distance: Some(4.0)
                }))
            );
        });
    }

    #[test]
    fn test_sidestep_out_rejects_zero_shift() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 104.0);
        tank.direction = Direction::Up;
        let mut bot = make_tank(2, TankSide::Bot, 100.0, 91.0);
        bot.direction = Direction::Right;
        fixture.run(|context| {
            assert_eq!(
                sidestep(&tank, context, &bot, SidestepMode::Out),
                Some(DefenseAction::Move(Input::Forward {
                    max_distance: Some(24.0)
                }))
            );
        });
    }

    #[test]
    fn test_sidestep_skips_blocked_shift() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Up;
        let mut bot = make_tank(2, TankSide::Bot, 100.0, 108.0);
        bot.direction = Direction::Right;
        fixture.terrain.set_brick(24, 26, true);
        fixture.run(|context| {
            assert_eq!(
                sidestep(&tank, context, &bot, SidestepMode::Out),
                Some(DefenseAction::Move(Input::Turn {
                    direction: Direction::Down
                }))
            );
        });
    }

    #[test]
    fn test_avoid_aim_without_bots() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Up;
        fixture.run(|context| assert_eq!(avoid_aim(&tank, context), None));
    }

    #[test]
    fn test_avoid_aim_ignores_single_hp_bot_when_aligned() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 80.0);
        tank.direction = Direction::Up;
        let mut bot = make_tank(2, TankSide::Bot, 100.0, 64.0);
        bot.direction = Direction::Down;
        fixture.tanks.push(bot);
        fixture.run(|context| assert_eq!(avoid_aim(&tank, context), None));
    }

    #[test]
    fn test_avoid_aim_duels_close_multi_hp_bot() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 80.0);
        tank.direction = Direction::Up;
        let mut bot = make_tank(2, TankSide::Bot, 100.0, 64.0);
        bot.direction = Direction::Down;
        bot.hp = 2;
        fixture.tanks.push(bot);
        fixture.run(|context| {
            assert_eq!(
                avoid_aim(&tank, context),
                Some(DefenseAction::Move(Input::Turn {
                    direction: Direction::Left
                }))
            );
        });
    }

    #[test]
    fn test_avoid_aim_aligns_with_misaligned_bot() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 94.0, 80.0);
        tank.direction = Direction::Up;
        let mut bot = make_tank(2, TankSide::Bot, 100.0, 64.0);
        bot.direction = Direction::Down;
        fixture.tanks.push(bot);
        fixture.run(|context| {
            assert_eq!(
                avoid_aim(&tank, context),
                Some(DefenseAction::Move(Input::Turn {
                    direction: Direction::Right
                }))
            );
        });
    }

    #[test]
    fn test_can_fire_requires_cooldown_and_no_live_bullet() {
        let mut fixture = Fixture::new();
        let mut bot = make_tank(1, TankSide::Bot, 0.0, 0.0);
        fixture.run(|context| assert!(can_fire(&bot, context)));
        bot.cooldown = 1.0;
        fixture.run(|context| assert!(!can_fire(&bot, context)));
        bot.cooldown = 0.0;
        fixture.bullets.push(make_bullet(
            1,
            TankSide::Bot,
            1,
            Direction::Up,
            0.1,
            0.0,
            0.0,
        ));
        fixture.run(|context| assert!(!can_fire(&bot, context)));
        fixture.bullets[0].dead = true;
        fixture.run(|context| assert!(can_fire(&bot, context)));
        fixture.bullets[0].dead = false;
        fixture.bullets[0].tank_id = 2;
        fixture.run(|context| assert!(can_fire(&bot, context)));
    }

    #[test]
    fn test_hold_before_aim_none_without_lanes() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Right;
        fixture.run(|context| {
            assert_eq!(hold_before_aim(&tank, context, Direction::Right), None);
        });
    }

    #[test]
    fn test_hold_before_aim_moves_to_first_free_grid_point() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Up;
        tank.rx = 96.0;
        tank.ry = 100.0;
        let mut bot = make_tank(2, TankSide::Bot, 90.0, 40.0);
        bot.direction = Direction::Down;
        fixture.tanks.push(bot);
        fixture.run(|context| {
            assert_eq!(
                hold_before_aim(&tank, context, Direction::Right),
                Some(DefenseAction::Move(Input::Forward {
                    max_distance: Some(4.0)
                }))
            );
        });
    }

    #[test]
    fn test_hold_before_aim_waits_on_grid() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 96.0, 100.0);
        tank.direction = Direction::Right;
        let mut bot = make_tank(2, TankSide::Bot, 107.0, 40.0);
        bot.direction = Direction::Down;
        fixture.tanks.push(bot);
        fixture.run(|context| {
            assert_eq!(
                hold_before_aim(&tank, context, Direction::Right),
                Some(DefenseAction::Hold)
            );
        });
    }

    #[test]
    fn test_hold_before_aim_turns_to_opposite_target() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Right;
        let mut bot = make_tank(2, TankSide::Bot, 111.0, 40.0);
        bot.direction = Direction::Down;
        fixture.tanks.push(bot);
        fixture.run(|context| {
            assert_eq!(
                hold_before_aim(&tank, context, Direction::Right),
                Some(DefenseAction::Move(Input::Turn {
                    direction: Direction::Left
                }))
            );
        });
    }

    #[test]
    fn test_hold_before_aim_holds_when_both_targets_fail() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Right;
        let mut bot = make_tank(2, TankSide::Bot, 111.0, 40.0);
        bot.direction = Direction::Down;
        let blocker = make_tank(3, TankSide::Player, 96.0, 100.0);
        fixture.tanks.extend([bot, blocker]);
        fixture.run(|context| {
            assert_eq!(
                hold_before_aim(&tank, context, Direction::Right),
                Some(DefenseAction::Hold)
            );
        });
    }

    #[test]
    fn test_hold_before_aim_ignores_bots_that_cannot_fire() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Right;
        let mut bot = make_tank(2, TankSide::Bot, 111.0, 40.0);
        bot.direction = Direction::Down;
        bot.cooldown = 100.0;
        fixture.tanks.push(bot);
        fixture.run(|context| {
            assert_eq!(hold_before_aim(&tank, context, Direction::Right), None);
        });
    }

    #[test]
    fn test_hold_before_aim_ignores_lane_already_containing_tank() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Right;
        let mut bot = make_tank(2, TankSide::Bot, 100.0, 80.0);
        bot.direction = Direction::Down;
        fixture.tanks.push(bot);
        fixture.run(|context| {
            assert_eq!(hold_before_aim(&tank, context, Direction::Right), None);
        });
    }
}
