use super::*;
use crate::types::{Direction, TankLevel};

#[derive(Default)]
struct RecordingAudio {
    sounds: Vec<SoundName>,
}

impl AudioPort for RecordingAudio {
    fn play(&mut self, name: SoundName) {
        self.sounds.push(name);
    }
}

fn tank(side: TankSide, level: TankLevel, direction: Direction) -> Tank {
    let mut tank = Tank::new(1, side, 100.0, 100.0);
    tank.level = level;
    tank.direction = direction;
    tank
}

#[test]
fn test_muzzle_offsets_by_direction() {
    let cases = [
        (Direction::Up, Point { x: 106.0, y: 100.0 }),
        (Direction::Down, Point { x: 106.0, y: 113.0 }),
        (Direction::Left, Point { x: 100.0, y: 106.0 }),
        (Direction::Right, Point { x: 113.0, y: 106.0 }),
    ];
    for (direction, expected) in cases {
        let tank = tank(TankSide::Player, TankLevel::Basic, direction);
        assert_eq!(bullet_start_position(&tank), expected);
    }
}

fn fire(
    tank: &mut Tank,
    request: bool,
    delta: f64,
    bullets: &mut Vec<Bullet>,
    audio: &mut RecordingAudio,
) {
    let mut ids = IdAllocator::new();
    fire_tank(tank, request, delta, bullets, &mut ids, audio);
}

#[test]
fn test_cooldown_gates_repeated_shots() {
    let mut tank = tank(TankSide::Player, TankLevel::Basic, Direction::Up);
    let mut bullets = Vec::new();
    let mut audio = RecordingAudio::default();

    fire(&mut tank, true, 16.0, &mut bullets, &mut audio);
    assert_eq!(bullets.len(), 1);
    assert_eq!(tank.cooldown, 300.0);

    fire(&mut tank, true, 16.0, &mut bullets, &mut audio);
    assert_eq!(bullets.len(), 1);
    assert_eq!(tank.cooldown, 284.0);

    fire(&mut tank, true, 300.0, &mut bullets, &mut audio);
    assert_eq!(bullets.len(), 1);
    assert_eq!(tank.cooldown, -16.0);

    bullets.clear();
    fire(&mut tank, true, 16.0, &mut bullets, &mut audio);
    assert_eq!(bullets.len(), 1);
    assert_eq!(tank.cooldown, 300.0);
}

#[test]
fn test_bullet_limit_blocks_fire() {
    let mut tank = tank(TankSide::Player, TankLevel::Power, Direction::Up);
    let mut bullets = Vec::new();
    let mut audio = RecordingAudio::default();
    fire(&mut tank, true, 16.0, &mut bullets, &mut audio);
    fire(&mut tank, true, 200.0, &mut bullets, &mut audio);
    fire(&mut tank, true, 16.0, &mut bullets, &mut audio);
    assert_eq!(bullets.len(), 2);
    assert_eq!(tank.cooldown, 200.0);

    fire(&mut tank, true, 200.0, &mut bullets, &mut audio);
    fire(&mut tank, true, 16.0, &mut bullets, &mut audio);
    assert_eq!(bullets.len(), 2);
    assert_eq!(tank.cooldown, 0.0);

    bullets[0].dead = true;
    fire(&mut tank, true, 16.0, &mut bullets, &mut audio);
    assert_eq!(bullets.len(), 3);
    assert_eq!(tank.cooldown, 200.0);
}

#[test]
fn test_blocked_request_keeps_cooldown_zero() {
    let mut tank = tank(TankSide::Player, TankLevel::Basic, Direction::Up);
    let mut bullets = Vec::new();
    let mut audio = RecordingAudio::default();
    fire(&mut tank, true, 16.0, &mut bullets, &mut audio);
    bullets[0].dead = false;
    tank.cooldown = 0.0;
    fire(&mut tank, true, 16.0, &mut bullets, &mut audio);
    assert_eq!(bullets.len(), 1);
    assert_eq!(tank.cooldown, 0.0);
}

#[test]
fn test_only_players_play_the_shot_sound() {
    let mut player = tank(TankSide::Player, TankLevel::Basic, Direction::Up);
    let mut bot = tank(TankSide::Bot, TankLevel::Basic, Direction::Up);
    bot.id = 2;
    let mut bullets = Vec::new();
    let mut audio = RecordingAudio::default();
    fire(&mut player, true, 16.0, &mut bullets, &mut audio);
    fire(&mut bot, true, 16.0, &mut bullets, &mut audio);
    assert_eq!(audio.sounds, vec![SoundName::BulletShot]);
}

#[test]
fn test_uses_stat_tables() {
    let mut tank = tank(TankSide::Player, TankLevel::Armor, Direction::Right);
    let mut bullets = Vec::new();
    let mut audio = RecordingAudio::default();
    fire(&mut tank, true, 16.0, &mut bullets, &mut audio);
    assert_eq!(bullets[0].speed, 0.18);
    assert_eq!(bullets[0].power, 3);
    assert_eq!(bullets[0].direction, Direction::Right);
    assert_eq!((bullets[0].x, bullets[0].y), (113.0, 106.0));
}
