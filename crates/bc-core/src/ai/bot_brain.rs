//! Enemy bot brain: wander, dig and attack the eagle.

use crate::constants::BLOCK_SIZE;
use crate::entities::Tank;
use crate::physics::geometry::test_collide;
use crate::rng::SeededRng;
use crate::types::{Direction, Input, Point, TankSide};
use crate::values::{bullet_interval, bullet_limit};

use super::context::AIContext;
use super::controller::TankController;
use super::dig_path::{dig_distances, dig_path, DigOptions};
use super::env::{determine_fire, get_env, RelativePosition};
use super::fire_estimate::{calculate_fire_estimate_map, get_ai_fire_count, get_fire_resist};
use super::lane::{open_lane, scan_lane, should_dig, LaneHitKind};
use super::path_follower::{FollowStatus, PathFollower};
use super::pathfinding::find_path;
use super::spots::{around, get_tank_spot, Spot};

/// Brick layer cost when attacking the eagle.
///
/// Deliberately higher than the teammate's so bots only dig when it saves a
/// lot or is the only way out.
pub const DIG_LAYER_COST: f64 = 6.0;
/// Probability of attacking the eagle per plan call.
pub const ATTACK_CHANCE: f64 = 0.2;
/// Time over which the attack chance ramps up, in milliseconds.
pub const ATTACK_RAMP: f64 = 60_000.0;
/// Distance within which a side player is worth turning to, in pixels.
pub const AIM_RANGE: f64 = 6.0 * BLOCK_SIZE;
/// Probability of turning to a side player per fire decision.
pub const AIM_CHANCE: f64 = 0.05;
/// Time over which the aim chance ramps up, in milliseconds.
pub const AIM_RAMP: f64 = 60_000.0;
/// Time spent turned towards the aim direction, in milliseconds.
pub const AIM_HOLD: f64 = 300.0;
/// Cooldown after hitting the eagle wall or eagle, in milliseconds.
pub const BASE_HIT_PENALTY: f64 = 3000.0;
/// Direction check order.
pub const DIRECTIONS: [Direction; 4] = [
    Direction::Up,
    Direction::Down,
    Direction::Left,
    Direction::Right,
];

/// Linear ramp from 0 to `max` over `ramp` milliseconds.
pub fn ramped_chance(max: f64, ramp: f64, time: f64) -> f64 {
    max * (time / ramp).min(1.0)
}

/// Phase of the bot brain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BotPhase {
    /// Choosing a goal.
    #[default]
    Planning,
    /// Walking the chosen path.
    Following,
    /// Turning towards the eagle.
    AttackTurning,
    /// Burst-firing at the eagle.
    AttackFiring,
    /// Short pause before replanning.
    Waiting,
}

/// Picks a random passable spot.
///
/// Up to 1000 uniform attempts, each consuming one draw; then falls back to
/// the first passable spot, or `None` when there is none.
pub fn random_passable_spot(spots: &[Spot], random: &mut SeededRng) -> Option<usize> {
    if spots.is_empty() {
        return None;
    }
    for _ in 0..1000 {
        let t = (random.next_f64() * spots.len() as f64).floor() as usize;
        if spots[t].can_pass {
            return Some(t);
        }
    }
    spots.iter().position(|spot| spot.can_pass)
}

/// Per-bot frame state machine.
#[derive(Debug)]
pub struct BotBrain {
    phase: BotPhase,
    follower: PathFollower,
    goal_is_eagle: bool,
    dig_route: bool,
    digging: bool,
    fire_timer: f64,
    attack_fire_count: u32,
    wait_timer: f64,
    aim_direction: Option<Direction>,
    aim_timer: f64,
    base_penalty: f64,
}

impl Default for BotBrain {
    fn default() -> Self {
        Self::new()
    }
}

impl BotBrain {
    /// Creates a brain in the planning phase with the initial fire timer.
    pub fn new() -> Self {
        Self {
            phase: BotPhase::Planning,
            follower: PathFollower::default(),
            goal_is_eagle: false,
            dig_route: false,
            digging: false,
            fire_timer: 300.0,
            attack_fire_count: 0,
            wait_timer: 0.0,
            aim_direction: None,
            aim_timer: 0.0,
            base_penalty: 0.0,
        }
    }

    /// Current phase.
    pub fn phase(&self) -> BotPhase {
        self.phase
    }

    /// Moves the tank for one tick and returns the movement intent.
    fn move_tank(&mut self, tank: &Tank, context: &mut AIContext<'_>, delta: f64) -> Option<Input> {
        self.base_penalty = (self.base_penalty - delta).max(0.0);
        if let Some(aim) = self.aim_direction {
            self.aim_timer -= delta;
            if self.aim_timer > 0.0 {
                return if tank.direction == aim {
                    None
                } else {
                    Some(Input::Turn { direction: aim })
                };
            }
            self.aim_direction = None;
        }
        match self.phase {
            BotPhase::Planning => {
                self.plan(tank, context);
                None
            }
            BotPhase::Following => {
                self.digging = self.dig_route
                    && self.follower.advancing(tank).is_some()
                    && should_dig(context.terrain, tank);
                if self.digging {
                    return None;
                }
                let step = self.follower.step(tank, delta);
                match step.status {
                    FollowStatus::Blocked => self.plan(tank, context),
                    FollowStatus::Arrived => self.arrive(),
                    FollowStatus::Moving => {}
                }
                step.movement
            }
            BotPhase::AttackTurning => {
                self.phase = BotPhase::AttackFiring;
                let eagle = context.terrain.eagle()?;
                Some(Input::Turn {
                    direction: RelativePosition::new(
                        Point {
                            x: tank.x,
                            y: tank.y,
                        },
                        eagle,
                    )
                    .primary_direction(),
                })
            }
            BotPhase::AttackFiring => None,
            BotPhase::Waiting => {
                self.wait_timer -= delta;
                if self.wait_timer <= 0.0 {
                    self.phase = BotPhase::Planning;
                }
                None
            }
        }
    }

    /// Whether to fire now, honouring the base penalty.
    fn decide_fire(&mut self, tank: &Tank, context: &mut AIContext<'_>, delta: f64) -> bool {
        let want = self.want_fire(tank, context, delta);
        want && !(self.base_penalty > 0.0 && self.aims_at_base(tank, context))
    }

    /// Priority among the fire modes; may mutate state.
    fn want_fire(&mut self, tank: &Tank, context: &mut AIContext<'_>, delta: f64) -> bool {
        if self.phase == BotPhase::Following && self.digging {
            return true;
        }
        if let Some(aim) = self.aim_direction {
            return tank.direction == aim;
        }
        if self.phase == BotPhase::AttackFiring {
            self.attack_fire(tank, context)
        } else {
            self.simple_fire(tank, context, delta)
        }
    }

    /// Chooses between attacking the eagle and wandering.
    fn plan(&mut self, tank: &Tank, context: &mut AIContext<'_>) {
        let start = get_tank_spot(Point {
            x: tank.x,
            y: tank.y,
        });
        let attack =
            context.random.next_f64() < ramped_chance(ATTACK_CHANCE, ATTACK_RAMP, context.time);
        if attack && self.base_penalty <= 0.0 {
            if let Some(eagle) = context.terrain.eagle() {
                if !context.terrain.eagle_broken() {
                    self.goal_is_eagle = true;
                    let eagle_spot = get_tank_spot(eagle);
                    let weak_spots = around(eagle_spot);
                    let estimate = calculate_fire_estimate_map(&weak_spots, context.terrain);
                    let candidates: Vec<usize> = estimate
                        .iter()
                        .filter(|(spot, value)| {
                            context.spots.get(*spot).is_some_and(|spot| spot.can_pass)
                                && get_fire_resist(value) <= 8
                        })
                        .map(|(spot, _)| spot)
                        .collect();
                    if !candidates.is_empty() {
                        let index =
                            (context.random.next_f64() * candidates.len() as f64).floor() as usize;
                        let target = candidates[index];
                        if let Some(target_estimate) = estimate.get(target) {
                            self.attack_fire_count = get_ai_fire_count(target_estimate);
                            let walk =
                                find_path(context.spots, start, &|spot: &Spot| spot.t == target);
                            let dig = dig_distances(
                                context.terrain,
                                start,
                                &DigOptions {
                                    layer_cost: Some(DIG_LAYER_COST),
                                    ..DigOptions::default()
                                },
                            );
                            let walk_cost = walk
                                .as_ref()
                                .map_or(f64::INFINITY, |path| path.len() as f64 - 1.0);
                            self.dig_route = dig.dist[target] < walk_cost;
                            let path = if self.dig_route {
                                dig_path(&dig, target)
                            } else {
                                walk
                            };
                            self.begin_path(tank, path.as_deref());
                            return;
                        }
                    }
                }
            }
        }
        self.goal_is_eagle = false;
        self.dig_route = false;
        let target = random_passable_spot(context.spots, context.random);
        let path = find_path(context.spots, start, &|spot: &Spot| Some(spot.t) == target);
        self.begin_path(tank, path.as_deref());
    }

    /// Starts following a path or waits briefly when it is unusable.
    fn begin_path(&mut self, tank: &Tank, path: Option<&[usize]>) {
        if !self.follower.begin(tank, path) {
            self.phase = BotPhase::Waiting;
            self.wait_timer = 200.0;
        } else if self.follower.done {
            self.arrive();
        } else {
            self.phase = BotPhase::Following;
        }
    }

    /// Handles reaching the end of a path.
    fn arrive(&mut self) {
        self.phase = if self.goal_is_eagle {
            BotPhase::AttackTurning
        } else {
            BotPhase::Planning
        };
    }

    /// Timed probabilistic fire with the optional side-aim turn.
    fn simple_fire(&mut self, tank: &Tank, context: &mut AIContext<'_>, delta: f64) -> bool {
        self.fire_timer -= delta;
        if self.fire_timer > 0.0 {
            return false;
        }
        self.fire_timer = bullet_interval(tank.stats());
        let aim = if self.phase == BotPhase::Following {
            self.side_target(tank, context)
        } else {
            None
        };
        if let Some(aim) = aim {
            if context.random.next_f64() < ramped_chance(AIM_CHANCE, AIM_RAMP, context.time) {
                self.aim_direction = Some(aim);
                self.aim_timer = AIM_HOLD;
                return false;
            }
        }
        let env = get_env(context.terrain, context.tanks, tank);
        determine_fire(tank, &env, &mut || context.random.next_f64())
    }

    /// Direction of a player within aim range in a perpendicular lane.
    fn side_target(&self, tank: &Tank, context: &AIContext<'_>) -> Option<Direction> {
        for direction in DIRECTIONS {
            if direction == tank.direction {
                continue;
            }
            let lane = open_lane(
                context.terrain,
                Point {
                    x: tank.x,
                    y: tank.y,
                },
                direction,
                AIM_RANGE,
            );
            if let Some(lane) = lane {
                if context.tanks.iter().any(|candidate| {
                    candidate.side == TankSide::Player
                        && candidate.alive
                        && test_collide(lane, candidate.rect(), -0.01)
                }) {
                    return Some(direction);
                }
            }
        }
        None
    }

    /// Whether a shot would reach the eagle or its outer wall.
    fn aims_at_base(&self, tank: &Tank, context: &AIContext<'_>) -> bool {
        let players: Vec<Tank> = context
            .tanks
            .iter()
            .filter(|candidate| candidate.side == TankSide::Player)
            .cloned()
            .collect();
        scan_lane(
            context.terrain,
            &players,
            Some(tank),
            Point {
                x: tank.x,
                y: tank.y,
            },
            tank.direction,
        )
        .hit
        .kind
            == LaneHitKind::Eagle
    }

    /// Burst fire at the eagle, limited by the shot counter and tank cooldown.
    fn attack_fire(&mut self, tank: &Tank, context: &AIContext<'_>) -> bool {
        if self.attack_fire_count == 0 || self.base_penalty > 0.0 {
            self.phase = BotPhase::Planning;
            return false;
        }
        let active = context
            .bullets
            .iter()
            .filter(|bullet| bullet.tank_id == tank.id && !bullet.dead)
            .count() as u32;
        let can_fire = tank.cooldown <= 0.0 && active < bullet_limit(tank.stats());
        if can_fire {
            self.attack_fire_count -= 1;
        }
        can_fire
    }
}

impl TankController for BotBrain {
    fn movement(&mut self, tank: &Tank, context: &mut AIContext<'_>, delta: f64) -> Option<Input> {
        self.move_tank(tank, context, delta)
    }

    fn fire(&mut self, tank: &Tank, context: &mut AIContext<'_>, delta: f64) -> bool {
        self.decide_fire(tank, context, delta)
    }

    fn on_base_hit(&mut self) {
        self.base_penalty = BASE_HIT_PENALTY;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ai/bot_brain.rs"]
mod tests;
