use super::*;
use crate::entities::{BulletInit, IdAllocator};
use crate::systems::fire::fire_tank;
use crate::types::{Direction, TankSide};

const DELTA: f64 = 16.0;

#[derive(Default)]
struct RecordingAudio {
    sounds: Vec<SoundName>,
}

impl AudioPort for RecordingAudio {
    fn play(&mut self, name: SoundName) {
        self.sounds.push(name);
    }
}

fn push_bullet(
    world: &mut BattleWorld,
    side: TankSide,
    tank_id: u64,
    direction: Direction,
    power: u8,
    x: f64,
    y: f64,
) -> u64 {
    let id = world.bullet_ids.next_id();
    world.bullets.push(Bullet::new(
        id,
        BulletInit {
            side,
            tank_id,
            direction,
            speed: 0.12,
            power,
            x,
            y,
        },
    ));
    id
}

fn test_bullet(id: u64, direction: Direction, x: f64, y: f64) -> Bullet {
    Bullet::new(
        id,
        BulletInit {
            side: TankSide::Player,
            tank_id: 1,
            direction,
            speed: 0.12,
            power: 1,
            x,
            y,
        },
    )
}

#[test]
fn test_integrates_signed_per_direction() {
    let mut bullets = vec![
        test_bullet(1, Direction::Up, 100.0, 100.0),
        test_bullet(2, Direction::Down, 100.0, 100.0),
        test_bullet(3, Direction::Left, 100.0, 100.0),
        test_bullet(4, Direction::Right, 100.0, 100.0),
    ];
    integrate_bullets(&mut bullets, 10.0);
    assert_eq!(bullets[0].y, 98.8);
    assert_eq!(bullets[1].y, 101.2);
    assert_eq!(bullets[2].x, 98.8);
    assert_eq!(bullets[3].x, 101.2);
    for bullet in &bullets {
        assert_eq!((bullet.last_x, bullet.last_y), (100.0, 100.0));
    }
}

#[test]
fn test_new_bullet_moves_full_step() {
    let mut world = BattleWorld::default();
    push_bullet(
        &mut world,
        TankSide::Player,
        1,
        Direction::Up,
        1,
        100.0,
        100.0,
    );
    let mut audio = RecordingAudio::default();
    world.update_bullets(DELTA, &mut audio);
    assert_eq!(world.bullets.len(), 1);
    assert_eq!(world.bullets[0].y, 100.0 - 0.12 * DELTA);
}

#[test]
fn test_pair_collision_truncates_positions() {
    let mut bullets = vec![
        test_bullet(1, Direction::Up, 10.0, 50.0),
        test_bullet(2, Direction::Down, 10.0, 46.0),
    ];
    integrate_bullets(&mut bullets, DELTA);
    let collisions = resolve_bullet_collisions(&mut bullets, DELTA);

    assert!(collisions[0].any);
    assert!(collisions[1].any);
    assert!(!collisions[0].explode);
    assert!(!collisions[1].explode);
    assert_eq!(collisions[0].rects.len(), 1);
    assert_eq!(collisions[0].rects[0].width, 0.0);

    let stop0 = collisions[0].stop.expect("first stop recorded");
    let stop1 = collisions[1].stop.expect("second stop recorded");
    assert!((stop0.y - 49.5).abs() < 1e-9);
    assert!((stop1.y - 46.5).abs() < 1e-9);
    assert_eq!(bullets[0].y, stop0.y);
    assert_eq!(bullets[1].y, stop1.y);
}

#[test]
fn test_pair_collision_creates_no_explosion() {
    let mut world = BattleWorld::default();
    push_bullet(
        &mut world,
        TankSide::Player,
        1,
        Direction::Up,
        1,
        10.0,
        50.0,
    );
    push_bullet(&mut world, TankSide::Bot, 2, Direction::Down, 1, 10.0, 46.0);
    let mut audio = RecordingAudio::default();
    world.update_bullets(DELTA, &mut audio);
    assert!(world.bullets.is_empty());
    assert!(world.explosions.is_empty());
}

#[test]
fn test_eagle_guard_is_thirty_two_square() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    assert_eq!(
        eagle_guard(&terrain),
        Some(Rect::new(88.0, 184.0, 32.0, 32.0))
    );
    assert_eq!(eagle_guard(&TerrainMap::new()), None);
}

#[test]
fn test_bullet_hits_eagle_and_explodes() {
    let mut world = BattleWorld::default();
    world.terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    push_bullet(
        &mut world,
        TankSide::Player,
        1,
        Direction::Up,
        1,
        100.0,
        200.0,
    );
    let mut audio = RecordingAudio::default();
    world.update_bullets(DELTA, &mut audio);
    assert_eq!(world.explosions.len(), 1);
    assert!(world.terrain.eagle_broken());
    assert!(world.bullets.is_empty());
}

#[test]
fn test_boundary_brick_is_hit() {
    let mut world = BattleWorld::default();
    world.terrain.set_brick(3, 4, true);
    world
        .bullets
        .push(test_bullet(1, Direction::Right, 10.0, 10.0));
    let mut audio = RecordingAudio::default();
    world.update_bullets(25.0, &mut audio);
    assert!(!world.terrain.brick_at(3, 4));
    assert_eq!(world.explosions.len(), 1);
}

#[test]
fn test_border_collision_is_inclusive() {
    let mut world = BattleWorld::default();
    push_bullet(
        &mut world,
        TankSide::Player,
        1,
        Direction::Right,
        1,
        205.0,
        100.0,
    );
    push_bullet(
        &mut world,
        TankSide::Player,
        2,
        Direction::Right,
        1,
        204.0,
        120.0,
    );
    push_bullet(
        &mut world,
        TankSide::Player,
        3,
        Direction::Left,
        1,
        0.0,
        140.0,
    );
    push_bullet(
        &mut world,
        TankSide::Player,
        4,
        Direction::Left,
        1,
        1.0,
        160.0,
    );
    let mut audio = RecordingAudio::default();
    world.update_bullets(0.0, &mut audio);
    assert_eq!(world.explosions.len(), 2);
    assert_eq!(world.bullets.len(), 2);
}

#[test]
fn test_helmet_blocks_bullet() {
    let mut world = BattleWorld::default();
    world.spawn_tank(TankSide::Player, 100.0, 100.0);
    world.tanks[0].helmet_duration = 100.0;
    push_bullet(&mut world, TankSide::Bot, 2, Direction::Up, 1, 104.0, 108.0);
    let mut audio = RecordingAudio::default();
    let result = world.update_bullets(DELTA, &mut audio);
    assert!(world.bullets.is_empty());
    assert!(world.explosions.is_empty());
    assert!(result.tank_hits.is_empty());
    assert_eq!(world.tanks[0].helmet_duration, 100.0);
}

#[test]
fn test_bot_bullet_passes_through_bot() {
    let mut world = BattleWorld::default();
    world.spawn_tank(TankSide::Bot, 100.0, 100.0);
    push_bullet(&mut world, TankSide::Bot, 2, Direction::Up, 1, 104.0, 108.0);
    let mut audio = RecordingAudio::default();
    let result = world.update_bullets(DELTA, &mut audio);
    assert_eq!(world.bullets.len(), 1);
    assert!(world.explosions.is_empty());
    assert!(result.tank_hits.is_empty());
}

#[test]
fn test_friendly_fire_hits_player() {
    let mut world = BattleWorld::default();
    let shooter = world.spawn_tank(TankSide::Player, 200.0, 200.0);
    let target = world.spawn_tank(TankSide::Player, 100.0, 100.0);
    let bullet = push_bullet(
        &mut world,
        TankSide::Player,
        shooter,
        Direction::Up,
        1,
        104.0,
        108.0,
    );
    let mut audio = RecordingAudio::default();
    let result = world.update_bullets(DELTA, &mut audio);
    assert_eq!(
        result.tank_hits,
        vec![TankHit {
            bullet_id: bullet,
            tank_id: target,
            side: TankSide::Player,
            shooter_id: shooter,
        }]
    );
    assert_eq!(world.explosions.len(), 1);
}

#[test]
fn test_steel_only_breaks_with_power_three() {
    let mut weak = BattleWorld::default();
    weak.terrain.set_steel(1, 1, true);
    push_bullet(
        &mut weak,
        TankSide::Player,
        1,
        Direction::Right,
        1,
        10.0,
        10.0,
    );
    let mut audio = RecordingAudio::default();
    weak.update_bullets(DELTA, &mut audio);
    assert!(weak.terrain.steel_at(1, 1));

    let mut strong = BattleWorld::default();
    strong.terrain.set_steel(1, 1, true);
    push_bullet(
        &mut strong,
        TankSide::Player,
        1,
        Direction::Right,
        3,
        10.0,
        10.0,
    );
    let mut audio = RecordingAudio::default();
    strong.update_bullets(DELTA, &mut audio);
    assert!(!strong.terrain.steel_at(1, 1));
}

#[test]
fn test_reports_base_hitters_for_bot_bullets() {
    let mut world = BattleWorld::default();
    world.terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    world.terrain.set_brick(51, 24, true);
    push_bullet(&mut world, TankSide::Bot, 7, Direction::Up, 1, 100.0, 200.0);
    let mut audio = RecordingAudio::default();
    let result = world.update_bullets(DELTA, &mut audio);
    assert_eq!(result.base_hitters, vec![7]);

    let mut player_world = BattleWorld::default();
    player_world
        .terrain
        .set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    push_bullet(
        &mut player_world,
        TankSide::Player,
        7,
        Direction::Up,
        1,
        100.0,
        200.0,
    );
    let mut audio = RecordingAudio::default();
    let result = player_world.update_bullets(DELTA, &mut audio);
    assert!(result.base_hitters.is_empty());
}

#[test]
fn test_audio_priority_prefers_steel_and_border() {
    let mut both = BattleWorld::default();
    both.terrain.set_brick(2, 2, true);
    both.terrain.set_steel(1, 1, true);
    push_bullet(
        &mut both,
        TankSide::Player,
        1,
        Direction::Right,
        1,
        10.0,
        10.0,
    );
    let mut audio = RecordingAudio::default();
    both.update_bullets(DELTA, &mut audio);
    assert_eq!(audio.sounds, vec![SoundName::BulletHit1]);

    let mut brick_only = BattleWorld::default();
    brick_only.terrain.set_brick(2, 2, true);
    push_bullet(
        &mut brick_only,
        TankSide::Player,
        1,
        Direction::Right,
        1,
        10.0,
        10.0,
    );
    let mut audio = RecordingAudio::default();
    brick_only.update_bullets(DELTA, &mut audio);
    assert_eq!(audio.sounds, vec![SoundName::BulletHit2]);
}

fn shoot_mate(helmet_duration: f64) -> (BulletTickResult, BattleWorld) {
    let mut world = BattleWorld::default();
    let mate_id = world.spawn_tank(TankSide::Player, 96.0, 96.0);
    world.tanks[0].helmet_duration = helmet_duration;
    push_bullet(
        &mut world,
        TankSide::Player,
        mate_id + 1,
        Direction::Down,
        1,
        102.0,
        90.0,
    );
    let mut audio = RecordingAudio::default();
    let result = world.update_bullets(100.0, &mut audio);
    (result, world)
}

#[test]
fn test_vanishes_bullet_on_helmeted_teammate() {
    let (result, world) = shoot_mate(1000.0);
    assert!(result.tank_hits.is_empty());
    assert!(world.bullets.is_empty());
    assert!(world.explosions.is_empty());

    let (result, _) = shoot_mate(0.0);
    assert_eq!(result.tank_hits.len(), 1);
}

#[test]
fn test_cancels_bullet_hit_after_muzzle_counter_shot() {
    const STEP_MS: f64 = 1000.0 / 60.0;
    let mut world = BattleWorld::default();
    let tank_id = world.spawn_tank(TankSide::Player, 80.0, 80.0);
    world.tanks[0].direction = Direction::Right;
    push_bullet(
        &mut world,
        TankSide::Bot,
        tank_id + 1,
        Direction::Left,
        2,
        98.0,
        86.0,
    );
    world.bullets[0].speed = 0.24;

    let mut audio = RecordingAudio::default();
    let mut bullet_ids = IdAllocator::new();
    fire_tank(
        &mut world.tanks[0],
        true,
        STEP_MS,
        &mut world.bullets,
        &mut bullet_ids,
        &mut audio,
    );
    assert_eq!(world.bullets.len(), 2);

    let result = world.update_bullets(STEP_MS, &mut audio);
    assert!(world.bullets.is_empty());
    assert!(result.tank_hits.is_empty());
}

#[test]
fn test_compaction_preserves_order() {
    let mut world = BattleWorld::default();
    world.terrain.set_brick(29, 2, true);
    let first = push_bullet(
        &mut world,
        TankSide::Player,
        1,
        Direction::Up,
        1,
        8.0,
        180.0,
    );
    push_bullet(
        &mut world,
        TankSide::Player,
        2,
        Direction::Up,
        1,
        8.0,
        120.0,
    );
    let third = push_bullet(&mut world, TankSide::Player, 3, Direction::Up, 1, 8.0, 60.0);
    let mut audio = RecordingAudio::default();
    world.update_bullets(DELTA, &mut audio);
    let ids: Vec<u64> = world.bullets.iter().map(|bullet| bullet.id).collect();
    assert_eq!(ids, vec![first, third]);
    assert_eq!(world.explosions.len(), 1);
}

#[test]
fn test_small_explosion_is_placed_at_bullet_center() {
    let mut world = BattleWorld::default();
    world.terrain.set_brick(29, 2, true);
    push_bullet(
        &mut world,
        TankSide::Player,
        1,
        Direction::Up,
        1,
        8.0,
        120.0,
    );
    let mut audio = RecordingAudio::default();
    world.update_bullets(DELTA, &mut audio);
    assert_eq!(world.explosions.len(), 1);
    let explosion = &world.explosions[0];
    assert_eq!(explosion.kind, ExplosionKind::Small);
    assert_eq!((explosion.cx, explosion.cy), (10.0, 122.0));
}
