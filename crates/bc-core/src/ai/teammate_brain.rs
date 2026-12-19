//! Teammate brain: autopilot for a player tank.
//!
//! Replans every 300 ms and picks the cheapest of these goals: a shooting
//! position against a bot, a power-up, an open-defense dig route in single
//! player, or guarding the eagle. Paths may dig through brick (one layer
//! costs a few spot steps) and prefer not to cross bot aim lines. In two
//! player mode player one covers the left half and player two the right one.
//! The brain only emits intents; sliding and other player rules stay in the
//! driver.

use std::collections::BTreeMap;

use crate::constants::BLOCK_SIZE;
use crate::entities::{PowerUp, Tank};
use crate::map::TerrainMap;
use crate::physics::geometry::{get_direction_info, js_round, test_collide, Axis};
use crate::physics::rect::Rect;
use crate::session::Pilot;
use crate::types::{Direction, Input, Point, TankSide};

use super::context::AIContext;
use super::controller::TankController;
use super::defense::defense_routes;
use super::dig_path::{
    dig_distances, dig_path, diggable, has_bricks, DigGraph, DigOptions, BRICK_LAYER_COST,
};
use super::eagle_threat::{eagle_reach_steps, eagle_reach_time};
use super::env::RelativePosition;
use super::lane::{scan_lane, should_dig, LaneHitKind};
use super::path_follower::{FollowStatus, PathFollower};
use super::self_defense::{
    avoid_aim, counter_fire, exposure_costs, hold_before_aim, incoming_bullet, steps_into_bullet,
    DefenseAction,
};
use super::spots::{spot_to_tank_pos, N};

/// Time between two plans, in milliseconds.
pub const REPLAN_INTERVAL: f64 = 300.0;
/// A bot that can reach an eagle firing spot within this time is prioritized.
pub const EAGLE_THREAT_TIME: f64 = 4000.0;
/// Longest brick shot worth taking while digging towards a bot, in pixels.
pub const MAX_FIRE_THROUGH_BRICK: f64 = 6.0 * BLOCK_SIZE;
/// Lateral tolerance when lining up with a bot, in pixels.
pub const ALIGN_TOLERANCE: f64 = 4.0;
/// Discount for shooting a bot that threatens the eagle, in spot steps.
pub const DANGER_BONUS: f64 = 40.0;
/// Power-up bonus when no human plays.
pub const POWER_UP_BONUS_EAGER: f64 = 60.0;
/// Power-up bonus while a human plays.
pub const POWER_UP_BONUS_WITH_HUMAN: f64 = 10.0;
/// Discount for digging a route that helps the defense.
pub const OPEN_DEFENSE_BONUS: f64 = 30.0;
/// Cost of playing on the other player's half.
pub const SIDE_PENALTY: f64 = 5.0;
/// Cost of each 8 px offset from the guard position.
pub const GUARD_OFFSET_COST: f64 = 4.0;
/// Longest wait in front of a bot aim line, in milliseconds.
pub const MAX_AIM_WAIT: f64 = 1000.0;
/// How long a blocking area stays avoided, in milliseconds.
pub const AVOID_DURATION: f64 = 2000.0;
/// Time without displacement that counts as being stuck, in milliseconds.
pub const STALL_LIMIT: f64 = 1500.0;
/// How long a stalled goal area is banned, in milliseconds.
pub const BAN_DURATION: f64 = 5000.0;
/// Radius of the banned square around the goal spot, in spots.
pub const BAN_RADIUS: i32 = 2;

/// Direction check order.
pub const DIRECTIONS: [Direction; 4] = [
    Direction::Up,
    Direction::Down,
    Direction::Left,
    Direction::Right,
];

/// One candidate destination of the teammate brain.
#[derive(Debug, Clone)]
struct Goal {
    /// Destination spot.
    spot: usize,
    /// Direction to face on arrival; `None` means no turn needed.
    face: Option<Direction>,
    /// Estimated cost in spot steps.
    cost: f64,
    /// Graph used to walk there.
    graph: DigGraph,
    /// Walk to `route[0]` first, then follow the route to `spot`.
    route: Option<Vec<usize>>,
}

/// JavaScript-style sign: -1, 0 or 1.
fn js_sign(value: f64) -> i32 {
    if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        0
    }
}

/// 16x16 tank rectangle on a spot.
fn tank_rect_at(t: usize) -> Rect {
    let pos = spot_to_tank_pos(t);
    Rect::new(pos.x, pos.y, BLOCK_SIZE, BLOCK_SIZE)
}

/// The tank's spot, adjusted off blocked cells.
///
/// Tries the rounded coordinate first, then floor and ceil, rows outer and
/// columns inner, and returns the first diggable spot.
fn start_spot(terrain: &TerrainMap, tank: &Tank) -> Option<usize> {
    let around = |value: f64| {
        [
            js_round((value + 8.0) / 8.0),
            ((value + 8.0) / 8.0).floor(),
            ((value + 8.0) / 8.0).ceil(),
        ]
    };
    for row in around(tank.y) {
        for col in around(tank.x) {
            let t = row * N as f64 + col;
            if t < 0.0 || t >= (N * N) as f64 {
                continue;
            }
            let t = t as usize;
            if diggable(terrain, t) {
                return Some(t);
            }
        }
    }
    None
}

/// Spots from which a tank would pick the power-up up.
fn spots_on(power_up: &PowerUp) -> Vec<usize> {
    (0..N * N)
        .filter(|&t| test_collide(power_up.pickup_rect(), tank_rect_at(t), -0.5))
        .collect()
}

/// Minimum graph distance over a set of spots; infinity when empty.
fn nearest(graph: &DigGraph, spots: &[usize]) -> f64 {
    spots
        .iter()
        .fold(f64::INFINITY, |best, &t| best.min(graph.dist[t]))
}

/// Cost of playing on the other player's half.
fn side_penalty(pos: Point, side: i32) -> f64 {
    let center = pos.x + BLOCK_SIZE / 2.0 - crate::constants::FIELD_SIZE / 2.0;
    if side != 0 && js_sign(center) == -side {
        SIDE_PENALTY
    } else {
        0.0
    }
}

/// Autopilot brain of a player tank.
#[derive(Debug)]
pub struct TeammateBrain {
    follower: PathFollower,
    goal: Option<Goal>,
    following: bool,
    /// Already on the goal, or no goal at all.
    arrived: bool,
    digging: bool,
    /// Countering an incoming bullet or adjusting position against a bot.
    countering: bool,
    evading: bool,
    /// Waiting for a bullet to pass.
    holding: bool,
    /// How long the tank has waited in front of a bot aim line.
    aim_wait: f64,
    /// A bot could reach the eagle quickly at the last plan.
    eagle_threatened: bool,
    replan_timer: f64,
    stall: f64,
    last_x: f64,
    last_y: f64,
    /// Spot -> time until which it is not chosen as a goal.
    banned: BTreeMap<i64, f64>,
    /// Spot -> time until which pathfinding avoids it.
    avoided: BTreeMap<usize, f64>,
}

impl Default for TeammateBrain {
    fn default() -> Self {
        Self::new()
    }
}

impl TeammateBrain {
    /// Creates a brain without a goal.
    pub fn new() -> Self {
        Self {
            follower: PathFollower::default(),
            goal: None,
            following: false,
            arrived: true,
            digging: false,
            countering: false,
            evading: false,
            holding: false,
            aim_wait: 0.0,
            eagle_threatened: false,
            replan_timer: 0.0,
            stall: 0.0,
            last_x: f64::NAN,
            last_y: f64::NAN,
            banned: BTreeMap::new(),
            avoided: BTreeMap::new(),
        }
    }

    /// Movement intent of one tick.
    fn move_tank(&mut self, tank: &Tank, context: &AIContext<'_>, delta: f64) -> Option<Input> {
        self.watch_stall(tank, context, delta);
        self.digging = false;
        self.holding = false;
        let threat = if tank.helmet_duration > 0.0 {
            None
        } else {
            incoming_bullet(tank, context)
        };
        let counter = threat.and_then(|bullet| counter_fire(tank, context, bullet));
        if let Some(counter) = counter {
            self.countering = true;
            return match counter {
                DefenseAction::Hold => None,
                DefenseAction::Move(input) => Some(input),
            };
        }
        let evade = if tank.helmet_duration > 0.0 {
            None
        } else {
            avoid_aim(tank, context)
        };
        if let Some(evade) = evade {
            self.evading = true;
            return match evade {
                DefenseAction::Hold => None,
                DefenseAction::Move(input) => Some(input),
            };
        }
        if self.countering || self.evading {
            self.countering = false;
            self.evading = false;
            self.following = false;
            self.replan_timer = 0.0;
        }
        self.replan_timer -= delta;
        if self.replan_timer <= 0.0 {
            self.replan_timer = REPLAN_INTERVAL;
            self.plan(tank, context);
        }
        if self.following {
            if self.follower.advancing(tank).is_some() && should_dig(context.terrain, tank) {
                self.digging = true;
                return None;
            }
            if self.follower.advancing(tank).is_some() && steps_into_bullet(tank, context) {
                self.holding = true;
                return None;
            }
            let heading = self.follower.heading();
            let hold = match heading {
                None => None,
                Some(_) if self.eagle_threatened => None,
                Some(heading) => hold_before_aim(tank, context, heading),
            };
            match hold {
                None => self.aim_wait = 0.0,
                Some(action) if self.aim_wait < MAX_AIM_WAIT => {
                    self.aim_wait += delta;
                    self.holding = true;
                    return match action {
                        DefenseAction::Hold => None,
                        DefenseAction::Move(input) => Some(input),
                    };
                }
                Some(_) => {}
            }
            let step = self.follower.step(tank, delta);
            if step.status == FollowStatus::Blocked {
                self.avoid_ahead(tank, context);
                self.following = false;
                self.replan_timer = 0.0;
                return None;
            }
            if step.status == FollowStatus::Arrived {
                self.following = false;
                self.arrived = true;
            }
            return step.movement;
        }
        if let Some(face) = self.goal.as_ref().and_then(|goal| goal.face) {
            if tank.direction != face {
                return Some(Input::Turn { direction: face });
            }
        }
        None
    }

    /// Whether to shoot this tick.
    fn fire(&mut self, tank: &Tank, context: &AIContext<'_>) -> bool {
        if self.digging || self.countering {
            return true;
        }
        let scan = scan_lane(
            context.terrain,
            context.tanks,
            Some(tank),
            Point {
                x: tank.x,
                y: tank.y,
            },
            tank.direction,
        );
        scan.hit.kind == LaneHitKind::Bot
            && (scan.bricks == 0 || scan.hit.distance <= MAX_FIRE_THROUGH_BRICK)
    }

    /// Bans the goal area when the tank is stuck without making progress.
    fn watch_stall(&mut self, tank: &Tank, context: &AIContext<'_>, delta: f64) {
        let moved = tank.x != self.last_x || tank.y != self.last_y;
        self.last_x = tank.x;
        self.last_y = tank.y;
        if moved
            || self.arrived
            || self.digging
            || self.countering
            || self.evading
            || self.holding
            || tank.frozen_timeout > 0.0
            || self.goal.is_none()
        {
            self.stall = 0.0;
            return;
        }
        self.stall += delta;
        if self.stall < STALL_LIMIT {
            return;
        }
        if let Some(goal) = &self.goal {
            for dr in -BAN_RADIUS..=BAN_RADIUS {
                for dc in -BAN_RADIUS..=BAN_RADIUS {
                    let t = goal.spot as i64 + i64::from(dr) * N as i64 + i64::from(dc);
                    self.banned.insert(t, context.time + BAN_DURATION);
                }
            }
        }
        self.stall = 0.0;
        self.following = false;
        self.replan_timer = 0.0;
    }

    /// Temporarily avoids the spots occupied by whatever blocks the tank.
    fn avoid_ahead(&mut self, tank: &Tank, context: &AIContext<'_>) {
        let (axis, delta) = get_direction_info(tank.direction);
        let mut front = tank.rect();
        match axis {
            Axis::X => {
                front.x += if delta > 0 { BLOCK_SIZE } else { -1.0 };
                front.width = 1.0;
            }
            Axis::Y => {
                front.y += if delta > 0 { BLOCK_SIZE } else { -1.0 };
                front.height = 1.0;
            }
        }
        let blockers: Vec<Rect> = context
            .tanks
            .iter()
            .filter(|other| {
                other.id != tank.id && other.alive && test_collide(other.rect(), front, -0.01)
            })
            .map(Tank::rect)
            .collect();
        let rects = if blockers.is_empty() {
            vec![front]
        } else {
            blockers
        };
        for t in 0..N * N {
            if rects
                .iter()
                .any(|rect| test_collide(*rect, tank_rect_at(t), -0.01))
            {
                self.avoided.insert(t, context.time + AVOID_DURATION);
            }
        }
    }

    /// Chooses a goal and starts following it.
    fn plan(&mut self, tank: &Tank, context: &AIContext<'_>) {
        let start = start_spot(context.terrain, tank);
        let goal = start.and_then(|start| self.choose_goal(tank, context, start));
        let (Some(start), Some(goal)) = (start, goal) else {
            self.goal = None;
            self.following = false;
            self.arrived = true;
            return;
        };
        if self.following
            && self
                .goal
                .as_ref()
                .is_some_and(|current| current.spot == goal.spot)
        {
            self.goal = Some(goal);
            return;
        }
        let path = match &goal.route {
            None => dig_path(&goal.graph, goal.spot),
            Some(route) => {
                let mut path = route
                    .first()
                    .and_then(|&head| dig_path(&goal.graph, head))
                    .unwrap_or_default();
                path.extend_from_slice(&route[1..]);
                Some(path)
            }
        };
        let different = goal.spot != start;
        self.goal = Some(goal);
        self.following = different && self.follower.begin(tank, path.as_deref());
        if self.following && self.follower.done {
            self.following = false;
        }
        self.arrived = !self.following;
    }

    /// Picks the cheapest open goal, falling back to guarding.
    fn choose_goal(&mut self, tank: &Tank, context: &AIContext<'_>, start: usize) -> Option<Goal> {
        let exposure = exposure_costs(context);
        let dig = {
            let avoided = &self.avoided;
            let avoid = move |t: usize| {
                avoided.get(&t).copied().unwrap_or(f64::NEG_INFINITY) > context.time
            };
            let extra = move |t: usize| exposure[t];
            dig_distances(
                context.terrain,
                start,
                &DigOptions {
                    layer_cost: None,
                    avoid: Some(&avoid),
                    extra_cost: Some(&extra),
                },
            )
        };
        let side = Self::side(tank, context);
        let mut goals = self.shooting_goals(tank, context, start, &dig, side);
        goals.extend(self.power_up_goals(tank, context, &dig));
        if side == 0 {
            goals.extend(Self::defense_goals(context, &dig, start));
        }
        goals.retain(|goal| Self::is_open(&self.banned, goal, context.time));
        if goals.is_empty() {
            goals = Self::guard_goals(context, &dig, side);
            goals.retain(|goal| Self::is_open(&self.banned, goal, context.time));
        }
        goals
            .into_iter()
            .reduce(|best, goal| if goal.cost < best.cost { goal } else { best })
    }

    /// Whether a goal's spot is not banned any more.
    fn is_open(banned: &BTreeMap<i64, f64>, goal: &Goal, time: f64) -> bool {
        banned
            .get(&(goal.spot as i64))
            .copied()
            .unwrap_or(f64::NEG_INFINITY)
            <= time
    }

    /// Positions from which a bot can be shot.
    fn shooting_goals(
        &mut self,
        tank: &Tank,
        context: &AIContext<'_>,
        start: usize,
        graph: &DigGraph,
        side: i32,
    ) -> Vec<Goal> {
        let bots: Vec<&Tank> = context
            .tanks
            .iter()
            .filter(|other| other.side == TankSide::Bot && other.alive)
            .collect();
        let others: Vec<&Tank> = context
            .tanks
            .iter()
            .filter(|other| other.id != tank.id && other.alive)
            .collect();
        let reach = eagle_reach_steps(context.terrain, context.spots);
        let dangerous = |bot: &Tank| eagle_reach_time(bot, &reach) <= EAGLE_THREAT_TIME;
        self.eagle_threatened = bots.iter().any(|bot| dangerous(bot));
        let mut goals = Vec::new();
        if bots.is_empty() {
            return goals;
        }
        for t in 0..N * N {
            if graph.dist[t] == f64::INFINITY {
                continue;
            }
            let pos = spot_to_tank_pos(t);
            let occupied = others
                .iter()
                .any(|other| test_collide(other.rect(), tank_rect_at(t), -0.01));
            if occupied && t != start {
                continue;
            }
            for bot in &bots {
                let rel = RelativePosition::new(pos, Point { x: bot.x, y: bot.y });
                for face in DIRECTIONS {
                    let info = rel.forward_info(face);
                    if info.length <= 0.0 || info.offset > ALIGN_TOLERANCE {
                        continue;
                    }
                    let scan = scan_lane(context.terrain, context.tanks, Some(tank), pos, face);
                    if scan.hit.kind != LaneHitKind::Bot
                        || (scan.bricks > 0 && scan.hit.distance > MAX_FIRE_THROUGH_BRICK)
                    {
                        continue;
                    }
                    let bonus = if dangerous(bot) { DANGER_BONUS } else { 0.0 };
                    let cost = graph.dist[t]
                        + side_penalty(pos, side)
                        + f64::from(scan.bricks) * BRICK_LAYER_COST
                        - bonus;
                    goals.push(Goal {
                        spot: t,
                        face: Some(face),
                        cost,
                        graph: graph.clone(),
                        route: None,
                    });
                }
            }
        }
        goals
    }

    /// Goals that go for a power-up, with only the nearer autopilot racing.
    fn power_up_goals(
        &mut self,
        tank: &Tank,
        context: &AIContext<'_>,
        graph: &DigGraph,
    ) -> Vec<Goal> {
        let power_ups: Vec<&PowerUp> = context
            .power_ups
            .iter()
            .filter(|power_up| !power_up.dead)
            .collect();
        if power_ups.is_empty() {
            return Vec::new();
        }
        let human_playing = context
            .players
            .iter()
            .zip(&context.pilots)
            .any(|(player, pilot)| player.is_some() && *pilot == Pilot::Human);
        let mate = context.players.iter().flatten().find_map(|id| {
            context
                .tanks
                .iter()
                .find(|other| other.id == *id && other.id != tank.id && other.alive)
        });
        let mate_start = if human_playing || mate.is_none() {
            None
        } else {
            mate.and_then(|mate| start_spot(context.terrain, mate))
        };
        let mate_graph =
            mate_start.map(|start| dig_distances(context.terrain, start, &DigOptions::default()));
        let mut goals = Vec::new();
        for power_up in power_ups {
            let spots = spots_on(power_up);
            let bonus = if human_playing {
                POWER_UP_BONUS_WITH_HUMAN
            } else {
                POWER_UP_BONUS_EAGER
            };
            if let Some(mate_graph) = &mate_graph {
                let mine = nearest(graph, &spots);
                let theirs = nearest(mate_graph, &spots);
                let own_index = context.players.iter().position(|p| *p == Some(tank.id));
                let nearer = mine < theirs || (mine == theirs && own_index == Some(0));
                if !nearer {
                    continue;
                }
            }
            for t in spots {
                if graph.dist[t] == f64::INFINITY {
                    continue;
                }
                goals.push(Goal {
                    spot: t,
                    face: None,
                    cost: graph.dist[t] - bonus,
                    graph: graph.clone(),
                    route: None,
                });
            }
        }
        goals
    }

    /// Dig routes that shorten the defense, walked from the near end.
    fn defense_goals(context: &AIContext<'_>, graph: &DigGraph, start: usize) -> Vec<Goal> {
        let mut goals = Vec::new();
        for route in defense_routes(context.terrain) {
            if route.is_empty() {
                continue;
            }
            let k = route.iter().position(|&t| t == start);
            let ordered: Vec<usize> = if let Some(k) = k {
                let bricks_after = route[k + 1..]
                    .iter()
                    .any(|&t| has_bricks(context.terrain, t));
                if bricks_after {
                    route[k..].to_vec()
                } else {
                    let mut prefix = route[..=k].to_vec();
                    prefix.reverse();
                    prefix
                }
            } else {
                let from_head = graph.dist[route[0]] <= graph.dist[route[route.len() - 1]];
                if from_head {
                    route
                } else {
                    let mut reversed = route;
                    reversed.reverse();
                    reversed
                }
            };
            let cost = graph.dist[ordered[0]] - OPEN_DEFENSE_BONUS;
            let Some(&last) = ordered.last() else {
                continue;
            };
            if cost == f64::INFINITY || ordered.len() < 2 {
                continue;
            }
            goals.push(Goal {
                spot: last,
                face: None,
                cost,
                graph: graph.clone(),
                route: Some(ordered),
            });
        }
        goals
    }

    /// Stands near the eagle: above it in single player, beside it otherwise.
    fn guard_goals(context: &AIContext<'_>, graph: &DigGraph, side: i32) -> Vec<Goal> {
        let Some(eagle) = context.terrain.eagle() else {
            return Vec::new();
        };
        let target = if side == 0 {
            Point {
                x: eagle.x,
                y: eagle.y - 1.5 * BLOCK_SIZE,
            }
        } else {
            Point {
                x: eagle.x + f64::from(side) * 1.5 * BLOCK_SIZE,
                y: eagle.y,
            }
        };
        let mut goals = Vec::new();
        for t in 0..N * N {
            if graph.dist[t] == f64::INFINITY {
                continue;
            }
            let pos = spot_to_tank_pos(t);
            let offset = ((pos.x - target.x).abs() + (pos.y - target.y).abs()) / 8.0;
            goals.push(Goal {
                spot: t,
                face: Some(Direction::Up),
                cost: graph.dist[t] + offset * GUARD_OFFSET_COST,
                graph: graph.clone(),
                route: None,
            });
        }
        goals
    }

    /// Two-player split: -1 for player one, 1 for player two, 0 otherwise.
    fn side(tank: &Tank, context: &AIContext<'_>) -> i32 {
        if context.players.iter().filter(|p| p.is_some()).count() < 2 {
            return 0;
        }
        if context.players.iter().position(|p| *p == Some(tank.id)) == Some(0) {
            -1
        } else {
            1
        }
    }
}

impl TankController for TeammateBrain {
    fn movement(&mut self, tank: &Tank, context: &mut AIContext<'_>, delta: f64) -> Option<Input> {
        self.move_tank(tank, context, delta)
    }

    fn fire(&mut self, tank: &Tank, context: &mut AIContext<'_>, _delta: f64) -> bool {
        self.fire(tank, context)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ai/teammate_brain.rs"]
mod tests;
