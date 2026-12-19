use super::*;
use crate::map::TerrainMap;
use crate::session::Pilot;
use crate::types::TankLevel;

fn tank() -> Tank {
    Tank::new(1, TankSide::Bot, 0.0, 0.0)
}

fn with_context(eagle: Option<Point>, test: impl FnOnce(&mut AIContext<'_>)) {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(eagle);
    let spots: Vec<Spot> = (0..crate::ai::spots::N * crate::ai::spots::N)
        .map(|t| Spot { t, can_pass: true })
        .collect();
    let mut rng = SeededRng::new(1);
    let mut context = AIContext {
        terrain: &terrain,
        tanks: &[],
        bullets: &[],
        power_ups: &[],
        restricted_areas: Vec::new(),
        spots: &spots,
        random: &mut rng,
        time: 0.0,
        stage_number: 1,
        players: vec![None],
        pilots: vec![Pilot::Human],
    };
    test(&mut context);
}

#[test]
fn test_constants_match_reference() {
    assert_eq!(DIG_LAYER_COST, 6.0);
    assert_eq!(ATTACK_CHANCE, 0.2);
    assert_eq!(ATTACK_RAMP, 60_000.0);
    assert_eq!(AIM_RANGE, 96.0);
    assert_eq!(AIM_CHANCE, 0.05);
    assert_eq!(AIM_RAMP, 60_000.0);
    assert_eq!(AIM_HOLD, 300.0);
    assert_eq!(BASE_HIT_PENALTY, 3000.0);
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
fn test_ramped_chance() {
    assert_eq!(ramped_chance(0.2, 60_000.0, 0.0), 0.0);
    assert_eq!(ramped_chance(0.2, 60_000.0, 30_000.0), 0.1);
    assert_eq!(ramped_chance(0.2, 60_000.0, 60_000.0), 0.2);
    assert_eq!(ramped_chance(0.2, 60_000.0, 120_000.0), 0.2);
}

#[test]
fn test_random_passable_spot_falls_back_after_thousand_draws() {
    let spots: Vec<Spot> = (0..crate::ai::spots::N * crate::ai::spots::N)
        .map(|t| Spot { t, can_pass: false })
        .collect();
    let mut rng = SeededRng::new(1);
    assert_eq!(random_passable_spot(&spots, &mut rng), None);

    let mut manual = SeededRng::new(1);
    for _ in 0..1000 {
        manual.next_f64();
    }
    assert_eq!(rng.next_f64(), manual.next_f64());
}

#[test]
fn test_random_passable_spot_finds_the_only_one() {
    let mut spots: Vec<Spot> = (0..crate::ai::spots::N * crate::ai::spots::N)
        .map(|t| Spot { t, can_pass: false })
        .collect();
    spots[5].can_pass = true;
    let mut rng = SeededRng::new(1);
    assert_eq!(random_passable_spot(&spots, &mut rng), Some(5));
}

#[test]
fn test_base_penalty_set_and_decayed() {
    let mut brain = BotBrain::new();
    TankController::on_base_hit(&mut brain);
    assert_eq!(brain.base_penalty, BASE_HIT_PENALTY);
    let tank = tank();
    with_context(None, |context| {
        brain.move_tank(&tank, context, 100.0);
    });
    assert_eq!(brain.base_penalty, BASE_HIT_PENALTY - 100.0);
}

#[test]
fn test_aim_override_turns_then_resumes() {
    let mut brain = BotBrain::new();
    brain.aim_direction = Some(Direction::Left);
    brain.aim_timer = 100.0;
    let mut tank = tank();
    tank.direction = Direction::Up;
    with_context(None, |context| {
        assert_eq!(
            brain.move_tank(&tank, context, 16.0),
            Some(Input::Turn {
                direction: Direction::Left
            })
        );
        tank.direction = Direction::Left;
        assert_eq!(brain.move_tank(&tank, context, 16.0), None);
        assert_eq!(brain.aim_timer, 68.0);
        brain.move_tank(&tank, context, 100.0);
    });
    assert_eq!(brain.aim_direction, None);
}

#[test]
fn test_waiting_returns_to_planning() {
    let mut brain = BotBrain::new();
    brain.phase = BotPhase::Waiting;
    brain.wait_timer = 10.0;
    let tank = tank();
    with_context(None, |context| {
        assert_eq!(brain.move_tank(&tank, context, 20.0), None);
    });
    assert_eq!(brain.phase, BotPhase::Planning);
}

#[test]
fn test_attack_turning_returns_turn_to_eagle() {
    let mut brain = BotBrain::new();
    brain.phase = BotPhase::AttackTurning;
    let tank = tank();
    with_context(Some(Point { x: 96.0, y: 192.0 }), |context| {
        assert_eq!(
            brain.move_tank(&tank, context, 16.0),
            Some(Input::Turn {
                direction: Direction::Down
            })
        );
    });
    assert_eq!(brain.phase, BotPhase::AttackFiring);
}

#[test]
fn test_attack_fire_budget_and_penalty() {
    let mut brain = BotBrain::new();
    brain.phase = BotPhase::AttackFiring;
    brain.attack_fire_count = 2;
    let tank = tank();
    with_context(None, |context| {
        assert!(brain.attack_fire(&tank, context));
        assert_eq!(brain.attack_fire_count, 1);
    });
    brain.base_penalty = 1.0;
    with_context(None, |context| {
        assert!(!brain.attack_fire(&tank, context));
    });
    assert_eq!(brain.phase, BotPhase::Planning);
}

#[test]
fn test_simple_fire_timer() {
    let mut brain = BotBrain::new();
    brain.fire_timer = 100.0;
    let tank = tank();
    with_context(None, |context| {
        assert!(!brain.simple_fire(&tank, context, 50.0));
        assert_eq!(brain.fire_timer, 50.0);
        brain.simple_fire(&tank, context, 60.0);
        assert_eq!(brain.fire_timer, bullet_interval(tank.stats()));
    });
}

#[test]
fn test_plan_wander_keeps_eagle_goal_clear() {
    let mut brain = BotBrain::new();
    let tank = tank();
    with_context(None, |context| {
        brain.plan(&tank, context);
    });
    assert!(!brain.goal_is_eagle);
    assert!(!brain.dig_route);
    assert!(matches!(
        brain.phase,
        BotPhase::Following | BotPhase::Waiting
    ));
}

#[test]
fn test_plan_attack_eventually_sets_eagle_goal() {
    let mut brain = BotBrain::new();
    let tank = tank();
    with_context(Some(Point { x: 96.0, y: 192.0 }), |context| {
        context.time = 200_000.0;
        for _ in 0..100 {
            brain.plan(&tank, context);
            if brain.goal_is_eagle {
                break;
            }
        }
    });
    assert!(brain.goal_is_eagle);
    assert!(brain.attack_fire_count >= 1);
}

#[test]
fn test_level_is_used_for_stats() {
    let mut tank = tank();
    tank.level = TankLevel::Power;
    assert_eq!(bullet_limit(tank.stats()), 1);
}
