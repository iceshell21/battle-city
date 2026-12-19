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
