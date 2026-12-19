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
