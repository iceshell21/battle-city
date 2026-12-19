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
mod tests {
    use super::*;
    use crate::ai::spots::Spot;
    use crate::entities::{Bullet, BulletInit};
    use crate::rng::SeededRng;
    use crate::types::PowerUpName;

    struct Fixture {
        terrain: TerrainMap,
        tanks: Vec<Tank>,
        bullets: Vec<Bullet>,
        power_ups: Vec<PowerUp>,
        spots: Vec<Spot>,
        players: Vec<Option<u64>>,
        pilots: Vec<Pilot>,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                terrain: TerrainMap::new(),
                tanks: Vec::new(),
                bullets: Vec::new(),
                power_ups: Vec::new(),
                spots: (0..N * N).map(|t| Spot { t, can_pass: true }).collect(),
                players: vec![None],
                pilots: vec![Pilot::Human],
            }
        }

        fn run<R>(&mut self, test: impl FnOnce(&mut AIContext<'_>) -> R) -> R {
            let mut rng = SeededRng::new(1);
            let mut context = AIContext {
                terrain: &self.terrain,
                tanks: &self.tanks,
                bullets: &self.bullets,
                power_ups: &self.power_ups,
                restricted_areas: Vec::new(),
                spots: &self.spots,
                random: &mut rng,
                time: 0.0,
                stage_number: 1,
                players: self.players.clone(),
                pilots: self.pilots.clone(),
            };
            test(&mut context)
        }
    }

    fn make_tank(id: u64, side: TankSide, x: f64, y: f64) -> Tank {
        Tank::new(id, side, x, y)
    }

    fn make_bot_bullet(id: u64, direction: Direction, speed: f64, x: f64, y: f64) -> Bullet {
        Bullet::new(
            id,
            BulletInit {
                side: TankSide::Bot,
                tank_id: 900,
                direction,
                speed,
                power: 1,
                x,
                y,
            },
        )
    }

    fn guard_goal(spot: usize, cost: f64) -> Goal {
        Goal {
            spot,
            face: Some(Direction::Up),
            cost,
            graph: DigGraph::new(),
            route: None,
        }
    }

    #[test]
    fn test_constants_have_expected_values() {
        assert_eq!(REPLAN_INTERVAL, 300.0);
        assert_eq!(EAGLE_THREAT_TIME, 4000.0);
        assert_eq!(MAX_FIRE_THROUGH_BRICK, 96.0);
        assert_eq!(ALIGN_TOLERANCE, 4.0);
        assert_eq!(DANGER_BONUS, 40.0);
        assert_eq!(POWER_UP_BONUS_EAGER, 60.0);
        assert_eq!(POWER_UP_BONUS_WITH_HUMAN, 10.0);
        assert_eq!(OPEN_DEFENSE_BONUS, 30.0);
        assert_eq!(SIDE_PENALTY, 5.0);
        assert_eq!(GUARD_OFFSET_COST, 4.0);
        assert_eq!(MAX_AIM_WAIT, 1000.0);
        assert_eq!(AVOID_DURATION, 2000.0);
        assert_eq!(STALL_LIMIT, 1500.0);
        assert_eq!(BAN_DURATION, 5000.0);
        assert_eq!(BAN_RADIUS, 2);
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
    fn test_start_spot_rounds_to_nearest_cell() {
        let terrain = TerrainMap::new();
        let tank = make_tank(1, TankSide::Player, 64.0, 64.0);
        assert_eq!(start_spot(&terrain, &tank), Some(9 * N + 9));
    }

    #[test]
    fn test_start_spot_falls_back_when_rounded_cell_blocked() {
        let mut terrain = TerrainMap::new();
        terrain.set_steel(8, 8, true);
        let tank = make_tank(1, TankSide::Player, 66.0, 66.0);
        assert_eq!(start_spot(&terrain, &tank), Some(9 * N + 10));
    }

    #[test]
    fn test_start_spot_returns_none_when_surrounded() {
        let mut terrain = TerrainMap::new();
        for row in 8..=10 {
            for col in 8..=10 {
                terrain.set_steel(row, col, true);
            }
        }
        let tank = make_tank(1, TankSide::Player, 64.0, 64.0);
        assert_eq!(start_spot(&terrain, &tank), None);
    }

    #[test]
    fn test_spots_on_collects_overlapping_pickup_area() {
        let power_up = PowerUp::new(1, PowerUpName::Star, 64.0, 96.0);
        let spots = spots_on(&power_up);
        assert_eq!(spots.len(), 9);
        assert!(spots.contains(&(13 * N + 9)));
        assert!(!spots.contains(&(11 * N + 8)));
    }

    #[test]
    fn test_nearest_uses_minimum_distance() {
        let terrain = TerrainMap::new();
        let start = 9 * N + 9;
        let graph = dig_distances(&terrain, start, &DigOptions::default());
        assert_eq!(nearest(&graph, &[start]), 0.0);
        assert_eq!(nearest(&graph, &[start, start + N]), 0.0);
        assert_eq!(nearest(&graph, &[start + N]), 1.0);
        assert_eq!(nearest(&graph, &[]), f64::INFINITY);
    }

    #[test]
    fn test_side_penalty_marks_other_half() {
        assert_eq!(side_penalty(Point { x: 0.0, y: 0.0 }, -1), 0.0);
        assert_eq!(side_penalty(Point { x: 0.0, y: 0.0 }, 1), SIDE_PENALTY);
        assert_eq!(side_penalty(Point { x: 0.0, y: 0.0 }, 0), 0.0);
        assert_eq!(side_penalty(Point { x: 96.0, y: 0.0 }, -1), 0.0);
        assert_eq!(side_penalty(Point { x: 96.0, y: 0.0 }, 1), 0.0);
        assert_eq!(side_penalty(Point { x: 192.0, y: 0.0 }, -1), SIDE_PENALTY);
        assert_eq!(side_penalty(Point { x: 192.0, y: 0.0 }, 1), 0.0);
    }

    #[test]
    fn test_new_brain_defaults() {
        let brain = TeammateBrain::new();
        assert!(brain.goal.is_none());
        assert!(!brain.following);
        assert!(brain.arrived);
        assert!(!brain.digging);
        assert!(!brain.countering);
        assert!(!brain.evading);
        assert!(!brain.holding);
        assert_eq!(brain.aim_wait, 0.0);
        assert_eq!(brain.replan_timer, 0.0);
        assert!(brain.banned.is_empty());
        assert!(brain.avoided.is_empty());
        assert!(brain.last_x.is_nan());
        assert!(TeammateBrain::default().goal.is_none());
    }

    #[test]
    fn test_move_counters_incoming_bullet() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Up;
        fixture
            .bullets
            .push(make_bot_bullet(1, Direction::Down, 0.1, 106.0, 80.0));
        let mut brain = TeammateBrain::new();
        let result = fixture.run(|context| brain.movement(&tank, context, 16.0));
        assert_eq!(result, None);
        assert!(brain.countering);
    }

    #[test]
    fn test_move_evades_bot_aim() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 94.0, 80.0);
        tank.direction = Direction::Up;
        let mut bot = make_tank(2, TankSide::Bot, 100.0, 64.0);
        bot.direction = Direction::Down;
        fixture.tanks.push(bot);
        let mut brain = TeammateBrain::new();
        let result = fixture.run(|context| brain.movement(&tank, context, 16.0));
        assert_eq!(
            result,
            Some(Input::Turn {
                direction: Direction::Right
            })
        );
        assert!(brain.evading);
    }

    #[test]
    fn test_move_clears_flags_and_replans() {
        let mut fixture = Fixture::new();
        let tank = make_tank(1, TankSide::Player, 96.0, 96.0);
        let mut brain = TeammateBrain::new();
        brain.countering = true;
        brain.evading = true;
        brain.following = true;
        let result = fixture.run(|context| brain.movement(&tank, context, 16.0));
        assert_eq!(result, None);
        assert!(!brain.countering);
        assert!(!brain.evading);
        assert!(!brain.following);
        assert!(brain.arrived);
        assert_eq!(brain.replan_timer, REPLAN_INTERVAL);
    }

    #[test]
    fn test_move_digs_brick_ahead() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 96.0, 96.0);
        tank.direction = Direction::Up;
        fixture.terrain.set_brick(23, 25, true);
        let path = [13 * N + 13, 12 * N + 13, 11 * N + 13];
        let mut brain = TeammateBrain::new();
        assert!(brain.follower.begin(&tank, Some(&path)));
        brain.following = true;
        brain.replan_timer = 1000.0;
        fixture.run(|context| {
            assert_eq!(
                brain.movement(&tank, context, 16.0),
                Some(Input::Turn {
                    direction: Direction::Up
                })
            );
            assert_eq!(brain.movement(&tank, context, 16.0), None);
        });
        assert!(brain.digging);
    }

    #[test]
    fn test_watch_stall_bans_after_limit() {
        let tank = make_tank(1, TankSide::Player, 96.0, 96.0);
        let mut brain = TeammateBrain::new();
        brain.goal = Some(guard_goal(351, 0.0));
        brain.arrived = false;
        brain.last_x = tank.x;
        brain.last_y = tank.y;
        let mut fixture = Fixture::new();
        fixture.run(|context| {
            brain.watch_stall(&tank, context, 1400.0);
            assert!(brain.banned.is_empty());
            brain.watch_stall(&tank, context, 100.0);
            assert_eq!(brain.banned.len(), 25);
            assert_eq!(
                brain.banned.get(&(351i64 - 2 * N as i64 - 2)),
                Some(&BAN_DURATION)
            );
            assert_eq!(brain.stall, 0.0);
            assert!(!brain.following);
            assert_eq!(brain.replan_timer, 0.0);
        });
    }

    #[test]
    fn test_watch_stall_resets_when_moved_or_arrived() {
        let tank = make_tank(1, TankSide::Player, 96.0, 96.0);
        let mut brain = TeammateBrain::new();
        brain.goal = Some(guard_goal(351, 0.0));
        brain.arrived = false;
        brain.last_x = 92.0;
        brain.last_y = 96.0;
        let mut fixture = Fixture::new();
        fixture.run(|context| {
            brain.watch_stall(&tank, context, 500.0);
            assert_eq!(brain.stall, 0.0);
            brain.watch_stall(&tank, context, 1000.0);
            assert_eq!(brain.stall, 1000.0);
            brain.arrived = true;
            brain.watch_stall(&tank, context, 100.0);
            assert_eq!(brain.stall, 0.0);
        });
    }

    #[test]
    fn test_avoid_ahead_marks_blocker_spots() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Right;
        fixture
            .tanks
            .push(make_tank(2, TankSide::Bot, 116.0, 100.0));
        let mut brain = TeammateBrain::new();
        fixture.run(|context| brain.avoid_ahead(&tank, context));
        assert_eq!(brain.avoided.len(), 16);
        assert_eq!(brain.avoided.get(&(12 * N + 14)), Some(&AVOID_DURATION));
    }

    #[test]
    fn test_avoid_ahead_uses_front_probe_without_blocker() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 100.0, 100.0);
        tank.direction = Direction::Right;
        let mut brain = TeammateBrain::new();
        fixture.run(|context| brain.avoid_ahead(&tank, context));
        assert_eq!(brain.avoided.len(), 8);
        assert!(brain.avoided.contains_key(&(12 * N + 14)));
        assert!(!brain.avoided.contains_key(&(12 * N + 13)));
    }

    #[test]
    fn test_plan_clears_goal_without_eagle() {
        let mut fixture = Fixture::new();
        let tank = make_tank(1, TankSide::Player, 96.0, 96.0);
        let mut brain = TeammateBrain::new();
        fixture.run(|context| brain.plan(&tank, context));
        assert!(brain.goal.is_none());
        assert!(brain.arrived);
        assert!(!brain.following);
    }

    #[test]
    fn test_plan_guards_eagle() {
        let mut fixture = Fixture::new();
        fixture.terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
        let tank = make_tank(1, TankSide::Player, 96.0, 176.0);
        let mut brain = TeammateBrain::new();
        fixture.run(|context| brain.plan(&tank, context));
        let goal = brain.goal.as_ref().expect("guard goal");
        assert_eq!(goal.spot, 22 * N + 13);
        assert_eq!(goal.face, Some(Direction::Up));
        assert!(brain.following);
        assert!(!brain.arrived);
    }

    #[test]
    fn test_plan_keeps_following_when_goal_unchanged() {
        let mut fixture = Fixture::new();
        fixture.terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
        let tank = make_tank(1, TankSide::Player, 96.0, 176.0);
        let mut brain = TeammateBrain::new();
        brain.goal = Some(guard_goal(22 * N + 13, 999.0));
        brain.following = true;
        fixture.run(|context| brain.plan(&tank, context));
        assert!(brain.following);
        assert_ne!(brain.goal.as_ref().expect("goal").cost, 999.0);
    }

    #[test]
    fn test_shooting_goals_finds_aligned_shot() {
        let mut fixture = Fixture::new();
        fixture.tanks.push(make_tank(2, TankSide::Bot, 96.0, 64.0));
        let mut tank = make_tank(1, TankSide::Player, 96.0, 96.0);
        tank.direction = Direction::Up;
        let mut brain = TeammateBrain::new();
        fixture.run(|context| {
            let start = start_spot(context.terrain, &tank).expect("start spot");
            let graph = dig_distances(context.terrain, start, &DigOptions::default());
            let goals = brain.shooting_goals(&tank, context, start, &graph, 0);
            assert!(!goals.is_empty());
            assert!(goals.iter().any(|goal| goal.face == Some(Direction::Up)));
            assert!(!brain.eagle_threatened);
        });
    }

    #[test]
    fn test_power_up_goals_applies_bonus() {
        let mut fixture = Fixture::new();
        fixture.pilots = vec![Pilot::Autopilot];
        fixture
            .power_ups
            .push(PowerUp::new(1, PowerUpName::Star, 64.0, 96.0));
        let tank = make_tank(1, TankSide::Player, 96.0, 96.0);
        let mut brain = TeammateBrain::new();
        fixture.run(|context| {
            let start = start_spot(context.terrain, &tank).expect("start spot");
            let graph = dig_distances(context.terrain, start, &DigOptions::default());
            let goals = brain.power_up_goals(&tank, context, &graph);
            assert!(!goals.is_empty());
            assert!(goals
                .iter()
                .all(|goal| goal.cost == graph.dist[goal.spot] - POWER_UP_BONUS_EAGER));
        });
        fixture.pilots = vec![Pilot::Human];
        fixture.players = vec![Some(1)];
        fixture.run(|context| {
            let start = start_spot(context.terrain, &tank).expect("start spot");
            let graph = dig_distances(context.terrain, start, &DigOptions::default());
            let goals = brain.power_up_goals(&tank, context, &graph);
            assert!(!goals.is_empty());
            assert!(goals
                .iter()
                .all(|goal| goal.cost == graph.dist[goal.spot] - POWER_UP_BONUS_WITH_HUMAN));
        });
    }

    #[test]
    fn test_power_up_goals_skips_when_mate_is_nearer() {
        let mut fixture = Fixture::new();
        fixture.pilots = vec![Pilot::Autopilot, Pilot::Autopilot];
        fixture.players = vec![Some(1), Some(2)];
        fixture
            .power_ups
            .push(PowerUp::new(1, PowerUpName::Star, 64.0, 96.0));
        fixture
            .tanks
            .push(make_tank(1, TankSide::Player, 160.0, 96.0));
        fixture
            .tanks
            .push(make_tank(2, TankSide::Player, 64.0, 96.0));
        let tank = fixture.tanks[0].clone();
        let mut brain = TeammateBrain::new();
        fixture.run(|context| {
            let start = start_spot(context.terrain, &tank).expect("start spot");
            let graph = dig_distances(context.terrain, start, &DigOptions::default());
            assert!(brain.power_up_goals(&tank, context, &graph).is_empty());
        });
    }

    #[test]
    fn test_defense_goals_empty_on_open_terrain() {
        let mut fixture = Fixture::new();
        fixture.terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
        let tank = make_tank(1, TankSide::Player, 96.0, 176.0);
        fixture.run(|context| {
            let start = start_spot(context.terrain, &tank).expect("start spot");
            let graph = dig_distances(context.terrain, start, &DigOptions::default());
            assert!(TeammateBrain::defense_goals(context, &graph, start).is_empty());
        });
    }

    #[test]
    fn test_guard_goals_line_up_with_eagle() {
        let mut fixture = Fixture::new();
        fixture.terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
        let tank = make_tank(1, TankSide::Player, 96.0, 176.0);
        fixture.run(|context| {
            let start = start_spot(context.terrain, &tank).expect("start spot");
            let graph = dig_distances(context.terrain, start, &DigOptions::default());
            let single = TeammateBrain::guard_goals(context, &graph, 0);
            let center = single
                .iter()
                .find(|goal| goal.spot == 22 * N + 13)
                .expect("spot above the eagle");
            assert_eq!(center.cost, graph.dist[22 * N + 13]);
            assert!(single.iter().all(|goal| goal.face == Some(Direction::Up)));
            let left = TeammateBrain::guard_goals(context, &graph, -1);
            let beside = left
                .iter()
                .find(|goal| goal.spot == 25 * N + 10)
                .expect("spot beside the eagle");
            assert_eq!(beside.cost, graph.dist[25 * N + 10]);
        });
    }

    #[test]
    fn test_side_splits_two_players() {
        let mut fixture = Fixture::new();
        let first = make_tank(1, TankSide::Player, 0.0, 0.0);
        fixture.run(|context| assert_eq!(TeammateBrain::side(&first, context), 0));
        fixture.players = vec![Some(1), Some(2)];
        fixture.run(|context| {
            assert_eq!(TeammateBrain::side(&first, context), -1);
            assert_eq!(
                TeammateBrain::side(&make_tank(2, TankSide::Player, 0.0, 0.0), context),
                1
            );
            assert_eq!(
                TeammateBrain::side(&make_tank(3, TankSide::Player, 0.0, 0.0), context),
                1
            );
        });
    }

    #[test]
    fn test_fire_priorities() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 96.0, 96.0);
        tank.direction = Direction::Up;
        fixture.tanks.push(make_tank(2, TankSide::Bot, 96.0, 64.0));
        let mut brain = TeammateBrain::new();
        fixture.run(|context| {
            assert!(brain.fire(&tank, context));
            brain.digging = true;
            assert!(brain.fire(&tank, context));
            brain.digging = false;
            brain.countering = true;
            assert!(brain.fire(&tank, context));
        });
    }

    #[test]
    fn test_fire_rejects_brick_beyond_range() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 96.0, 192.0);
        tank.direction = Direction::Up;
        fixture.tanks.push(make_tank(2, TankSide::Bot, 96.0, 0.0));
        fixture.terrain.set_brick(20, 25, true);
        let mut brain = TeammateBrain::new();
        fixture.run(|context| assert!(!brain.fire(&tank, context)));
    }

    #[test]
    fn test_fire_rejects_steel_and_player() {
        let mut fixture = Fixture::new();
        let mut tank = make_tank(1, TankSide::Player, 96.0, 96.0);
        tank.direction = Direction::Up;
        fixture.terrain.set_steel(10, 25, true);
        let mut brain = TeammateBrain::new();
        fixture.run(|context| assert!(!brain.fire(&tank, context)));
        let mut fixture = Fixture::new();
        fixture
            .tanks
            .push(make_tank(2, TankSide::Player, 96.0, 64.0));
        fixture.run(|context| assert!(!brain.fire(&tank, context)));
    }
}
