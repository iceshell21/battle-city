use super::*;

fn relative(dx: f64, dy: f64) -> RelativePosition {
    RelativePosition::new(
        Point { x: 10.0, y: 20.0 },
        Point {
            x: 10.0 + dx,
            y: 20.0 + dy,
        },
    )
}

fn barrier(kind: BarrierType, length: f64) -> BarrierInfo {
    BarrierInfo { kind, length }
}

fn env(
    ahead: BarrierInfo,
    eagle: Option<RelativePosition>,
    nearest_player: Option<RelativePosition>,
) -> TankEnv {
    TankEnv {
        eagle,
        nearest_player,
        barrier: BarrierByDirection {
            up: ahead,
            down: ahead,
            left: ahead,
            right: ahead,
        },
    }
}

fn tank(x: f64, y: f64, direction: Direction) -> Tank {
    let mut tank = Tank::new(1, TankSide::Bot, x, y);
    tank.direction = direction;
    tank
}

#[test]
fn test_relative_position_deltas() {
    let position = relative(30.0, -12.0);
    assert_eq!(position.dx, 30.0);
    assert_eq!(position.dy, -12.0);
    assert_eq!(position.absdx, 30.0);
    assert_eq!(position.absdy, 12.0);
}

#[test]
fn test_primary_direction() {
    assert_eq!(relative(10.0, 5.0).primary_direction(), Direction::Right);
    assert_eq!(relative(-10.0, 5.0).primary_direction(), Direction::Left);
    assert_eq!(relative(5.0, 10.0).primary_direction(), Direction::Down);
    assert_eq!(relative(5.0, -10.0).primary_direction(), Direction::Up);
    assert_eq!(relative(5.0, 5.0).primary_direction(), Direction::Down);
    assert_eq!(relative(0.0, 0.0).primary_direction(), Direction::Up);
}

#[test]
fn test_forward_info_per_direction() {
    let position = relative(30.0, 20.0);
    assert_eq!(
        position.forward_info(Direction::Left),
        ForwardInfo {
            length: -30.0,
            offset: 20.0
        }
    );
    assert_eq!(
        position.forward_info(Direction::Right),
        ForwardInfo {
            length: 30.0,
            offset: 20.0
        }
    );
    assert_eq!(
        position.forward_info(Direction::Up),
        ForwardInfo {
            length: -20.0,
            offset: 30.0
        }
    );
    assert_eq!(
        position.forward_info(Direction::Down),
        ForwardInfo {
            length: 20.0,
            offset: 30.0
        }
    );
}

#[test]
fn test_fire_thresholds() {
    assert_eq!(eagle_threshold(-1.0), 0.1);
    assert_eq!(eagle_threshold(96.0), 0.6);
    assert_eq!(eagle_threshold(96.5), 0.0);
    assert_eq!(player_tank_threshold(-1.0), 0.1);
    assert_eq!(player_tank_threshold(96.0), 0.5);
    assert_eq!(player_tank_threshold(96.5), 0.0);
    assert_eq!(destroyable_threshold(0.0), 0.6);
    assert_eq!(destroyable_threshold(300.0), -0.4);
    assert_eq!(idle_threshold(), 0.05);
}

#[test]
fn test_ahead_length_stops_out_of_field() {
    let tank = tank(0.0, 0.0, Direction::Up);
    let length = ahead_length(&tank, Direction::Up, 4.0, |_| false);
    assert!(length.is_infinite());
}

#[test]
fn test_ahead_length_is_quantized() {
    let tank = tank(64.0, 64.0, Direction::Right);
    let length = ahead_length(&tank, Direction::Right, 4.0, |rect| {
        rect.x + rect.width >= 90.0
    });
    assert_eq!(length, 8.0);
}

#[test]
fn test_ahead_length_without_hit_is_infinite() {
    let tank = tank(64.0, 64.0, Direction::Right);
    assert!(ahead_length(&tank, Direction::Right, 4.0, |_| false).is_infinite());
}

#[test]
fn test_look_ahead_classifies_brick() {
    let mut terrain = TerrainMap::new();
    terrain.set_brick(16, 25, true);
    let info = look_ahead(
        &terrain,
        &tank(64.0, 64.0, Direction::Right),
        Direction::Right,
    );
    assert_eq!(info.kind, BarrierType::Brick);
    assert_eq!(info.length, 20.0);
}

#[test]
fn test_look_ahead_prefers_steel_on_tie() {
    let mut terrain = TerrainMap::new();
    terrain.set_brick(16, 25, true);
    terrain.set_steel(8, 12, true);
    let info = look_ahead(
        &terrain,
        &tank(64.0, 64.0, Direction::Right),
        Direction::Right,
    );
    assert_eq!(info.kind, BarrierType::Steel);
    assert_eq!(info.length, 16.0);
}

#[test]
fn test_look_ahead_prefers_river_over_brick() {
    let mut terrain = TerrainMap::new();
    terrain.set_brick(16, 25, true);
    terrain.set_river(4, 6, true);
    let info = look_ahead(
        &terrain,
        &tank(64.0, 64.0, Direction::Right),
        Direction::Right,
    );
    assert_eq!(info.kind, BarrierType::River);
    assert_eq!(info.length, 16.0);
}

#[test]
fn test_look_ahead_border_distance() {
    let terrain = TerrainMap::new();
    let tank = tank(64.0, 64.0, Direction::Up);
    assert_eq!(
        look_ahead(&terrain, &tank, Direction::Right),
        barrier(BarrierType::Border, 128.0)
    );
    assert_eq!(
        look_ahead(&terrain, &tank, Direction::Up),
        barrier(BarrierType::Border, 64.0)
    );
    assert_eq!(
        look_ahead(&terrain, &tank, Direction::Down),
        barrier(BarrierType::Border, 128.0)
    );
    assert_eq!(
        look_ahead(&terrain, &tank, Direction::Left),
        barrier(BarrierType::Border, 64.0)
    );
}

#[test]
fn test_get_env_collects_eagle_and_player() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    let tanks = vec![
        Tank::new(1, TankSide::Player, 80.0, 80.0),
        Tank::new(2, TankSide::Player, 70.0, 70.0),
        Tank::new(3, TankSide::Bot, 64.0, 64.0),
    ];
    let subject = tank(64.0, 64.0, Direction::Right);
    let env = get_env(&terrain, &tanks, &subject);
    assert_eq!(env.eagle, Some(relative_to(&subject, 96.0, 192.0)));
    assert_eq!(env.nearest_player, Some(relative_to(&subject, 70.0, 70.0)));
    assert_eq!(env.barrier.up.kind, BarrierType::Border);
}

#[test]
fn test_get_env_ignores_dead_players_and_ties_keep_first() {
    let terrain = TerrainMap::new();
    let mut dead = Tank::new(1, TankSide::Player, 65.0, 65.0);
    dead.alive = false;
    let tanks = vec![
        Tank::new(2, TankSide::Player, 70.0, 70.0),
        Tank::new(3, TankSide::Player, 58.0, 58.0),
        dead,
    ];
    let subject = tank(64.0, 64.0, Direction::Right);
    let env = get_env(&terrain, &tanks, &subject);
    assert_eq!(env.eagle, None);
    assert_eq!(env.nearest_player, Some(relative_to(&subject, 70.0, 70.0)));
}

fn relative_to(tank: &Tank, x: f64, y: f64) -> RelativePosition {
    RelativePosition::new(
        Point {
            x: tank.x,
            y: tank.y,
        },
        Point { x, y },
    )
}

#[test]
fn test_determine_fire_draws_once() {
    let tank = tank(0.0, 0.0, Direction::Right);
    let environment = env(barrier(BarrierType::Border, 10.0), None, None);
    let mut draws = 0;
    let mut random = || {
        draws += 1;
        0.04
    };
    assert!(determine_fire(&tank, &environment, &mut random));
    assert_eq!(draws, 1);
}

#[test]
fn test_determine_fire_brick_rule() {
    let tank = tank(0.0, 0.0, Direction::Right);
    let environment = env(barrier(BarrierType::Brick, 30.0), None, None);
    let mut random = || 0.49;
    assert!(determine_fire(&tank, &environment, &mut random));
    let mut random = || 0.5;
    assert!(!determine_fire(&tank, &environment, &mut random));
}

#[test]
fn test_determine_fire_eagle_rule_needs_offset() {
    let tank = tank(0.0, 0.0, Direction::Right);
    let aligned = env(
        barrier(BarrierType::Border, 10.0),
        Some(RelativePosition {
            dx: 20.0,
            dy: 8.0,
            absdx: 20.0,
            absdy: 8.0,
        }),
        None,
    );
    let mut random = || 0.5;
    assert!(determine_fire(&tank, &aligned, &mut random));

    let misaligned = env(
        barrier(BarrierType::Border, 10.0),
        Some(RelativePosition {
            dx: 20.0,
            dy: 9.0,
            absdx: 20.0,
            absdy: 9.0,
        }),
        None,
    );
    let mut random = || 0.5;
    assert!(!determine_fire(&tank, &misaligned, &mut random));
}

#[test]
fn test_determine_fire_player_rule() {
    let tank = tank(0.0, 0.0, Direction::Right);
    let environment = env(
        barrier(BarrierType::Border, 10.0),
        None,
        Some(RelativePosition {
            dx: 50.0,
            dy: 0.0,
            absdx: 50.0,
            absdy: 0.0,
        }),
    );
    let mut random = || 0.49;
    assert!(determine_fire(&tank, &environment, &mut random));
    let mut random = || 0.5;
    assert!(!determine_fire(&tank, &environment, &mut random));
}

#[test]
fn test_determine_fire_idle_fallback() {
    let tank = tank(0.0, 0.0, Direction::Right);
    let environment = env(barrier(BarrierType::Border, 10.0), None, None);
    let mut random = || 0.04;
    assert!(determine_fire(&tank, &environment, &mut random));
    let mut random = || 0.05;
    assert!(!determine_fire(&tank, &environment, &mut random));
}
