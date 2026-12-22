//! Self-contained "fire" gallery demo world.
//!
//! Two player tanks fire on a real-time rhythm into a slowed world, hitting a
//! respawning bot or crossing the terrain layers. It reuses the battle world's
//! firing, bullet, explosion and flicker systems with a silent audio port.

use crate::constants::BLOCK_SIZE;
use crate::entities::explosion::{ExplosionKind, BIG_EXPLOSION_DURATION};
use crate::entities::{Flicker, Tank};
use crate::map::{parse_stage_map, TerrainMap};
use crate::systems::animation::update_animations;
use crate::systems::fire::fire_tank;
use crate::types::{AudioPort, Direction, Point, SoundName, TankColor, TankLevel, TankSide};
use crate::world::BattleWorld;

/// Map rows of the demo stage: a steel wall, river, forest, snow and bricks,
/// and an eagle in the bottom-right corner.
pub const DEMO_MAP: [&str; 13] = [
    "X  X  X  X  X  X  Ta X  X  X  X  X  X  ",
    "X  X  X  X  X  X  Ta X  X  X  X  X  X  ",
    "X  X  X  X  X  X  Ta X  X  X  X  X  X  ",
    "X  R  F  S  Bf Bf Ta X  X  X  X  X  X  ",
    "X  R  F  S  Bf Bf Ta X  X  X  X  X  X  ",
    "X  X  X  X  X  X  Ta X  X  X  X  X  X  ",
    "X  X  X  X  X  X  X  X  X  X  X  X  X  ",
    "X  X  X  X  X  X  X  X  X  X  X  X  X  ",
    "X  X  X  X  X  X  X  X  X  X  X  X  X  ",
    "X  X  X  X  X  X  X  X  X  X  X  X  X  ",
    "X  X  X  X  X  X  X  X  X  X  X  X  X  ",
    "X  X  X  X  X  X  X  X  X  X  X  X  X  ",
    "X  X  X  X  X  X  X  X  X  X  X  X  E  ",
];

/// Slowdown of the demo world relative to real time.
pub const SLOW: f64 = 5.0;
/// Real-time interval between player shots, in milliseconds.
pub const FIRE_INTERVAL: f64 = 3000.0;
/// Real-time wait before the bot reappears, in milliseconds.
pub const BOT_RESPAWN_DELAY: f64 = 7000.0;

/// No-op audio port of the demo.
#[derive(Debug, Default, Clone, Copy)]
pub struct SilentAudio;

impl AudioPort for SilentAudio {
    fn play(&mut self, _name: SoundName) {}
}

/// One player tank and its real-time firing rhythm.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shooter {
    tank_id: u64,
    timer: f64,
    pending: bool,
}

/// The gallery fire demo.
#[derive(Debug)]
pub struct FireDemo {
    /// Terrain, tanks, bullets, explosions and spawn flickers of the demo.
    pub world: BattleWorld,
    /// Slowed logical time in milliseconds.
    pub time: f64,
    /// Whether the demo is frozen.
    pub paused: bool,
    shooters: Vec<Shooter>,
    bot_respawn_timer: Option<f64>,
}

/// Map rows of the demo stage.
pub fn demo_map_rows() -> Vec<String> {
    DEMO_MAP.iter().map(|row| String::from(*row)).collect()
}

/// Terrain of the demo stage; a broken constant logs and yields an empty map.
fn demo_terrain() -> TerrainMap {
    match parse_stage_map(&demo_map_rows()) {
        Ok(terrain) => terrain,
        Err(error) => {
            tracing::error!(%error, "demo stage map failed to parse");
            TerrainMap::new()
        }
    }
}

impl Default for FireDemo {
    fn default() -> Self {
        Self::new()
    }
}

impl FireDemo {
    /// Builds the demo world with two spawning players and one bot.
    pub fn new() -> Self {
        tracing::debug!("fire demo created");
        let mut demo = Self {
            world: BattleWorld::new(demo_terrain()),
            time: 0.0,
            paused: false,
            shooters: Vec::new(),
            bot_respawn_timer: None,
        };
        demo.queue_player(0.5 * BLOCK_SIZE, TankColor::Yellow, TankLevel::Basic);
        demo.queue_player(3.5 * BLOCK_SIZE, TankColor::Green, TankLevel::Fast);
        demo.spawn_bot();
        demo
    }

    /// Queues a player spawn flicker at x = 0 facing right.
    fn queue_player(&mut self, y: f64, color: TankColor, level: TankLevel) {
        let tank_id = self.world.tank_ids.next_id();
        let mut tank = Tank::new(tank_id, TankSide::Player, 0.0, y);
        tank.direction = Direction::Right;
        tank.color = color;
        tank.level = level;
        let flicker_id = self.world.flicker_ids.next_id();
        self.world
            .flickers
            .push(Flicker::with_speed(flicker_id, tank, 2.0));
    }

    /// Queues a bot spawn flicker at (88, 8) facing left.
    fn spawn_bot(&mut self) {
        let tank_id = self.world.tank_ids.next_id();
        let mut tank = Tank::new(tank_id, TankSide::Bot, 5.5 * BLOCK_SIZE, 0.5 * BLOCK_SIZE);
        tank.direction = Direction::Left;
        let flicker_id = self.world.flicker_ids.next_id();
        self.world
            .flickers
            .push(Flicker::with_speed(flicker_id, tank, 1.5));
    }

    /// Advances the demo by a real-time delta.
    pub fn step(&mut self, real_delta: f64) {
        if self.paused {
            return;
        }
        let delta = real_delta / SLOW;
        let mut audio = SilentAudio;
        self.step_shooters(real_delta, delta, &mut audio);
        let outcome = self.world.update_bullets(delta, &mut audio);
        for hit in outcome.tank_hits {
            let Some(tank) = self
                .world
                .tanks
                .iter_mut()
                .find(|tank| tank.id == hit.tank_id)
            else {
                continue;
            };
            if tank.side != TankSide::Bot || !tank.alive {
                continue;
            }
            tank.alive = false;
            let center = Point {
                x: tank.x + 8.0,
                y: tank.y + 8.0,
            };
            self.world.spawn_explosion(center, ExplosionKind::Big);
            self.bot_respawn_timer = Some(BIG_EXPLOSION_DURATION * SLOW + BOT_RESPAWN_DELAY);
            tracing::debug!(tank_id = hit.tank_id, "demo bot destroyed");
        }
        update_animations(&mut self.world.explosions, delta);
        self.world.tanks.retain(|tank| tank.alive);
        self.promote_flickers(delta);
        self.respawn_bot(real_delta);
        self.time += delta;
    }

    /// Advances each player's real-time firing rhythm and fires.
    fn step_shooters(&mut self, real_delta: f64, delta: f64, audio: &mut SilentAudio) {
        for index in 0..self.shooters.len() {
            self.shooters[index].timer += real_delta;
            if self.shooters[index].timer >= FIRE_INTERVAL {
                self.shooters[index].timer -= FIRE_INTERVAL;
                self.shooters[index].pending = true;
            }
            let tank_id = self.shooters[index].tank_id;
            let pending = self.shooters[index].pending;
            let Some(position) = self.world.tanks.iter().position(|tank| tank.id == tank_id) else {
                continue;
            };
            let before = self.world.tanks[position].cooldown;
            fire_tank(
                &mut self.world.tanks[position],
                pending,
                delta,
                &mut self.world.bullets,
                &mut self.world.bullet_ids,
                audio,
            );
            if self.world.tanks[position].cooldown > before {
                self.shooters[index].pending = false;
            }
        }
    }

    /// Promotes finished spawn flickers into tanks and shooters.
    fn promote_flickers(&mut self, delta: f64) {
        let mut index = 0;
        while index < self.world.flickers.len() {
            self.world.flickers[index].advance(delta);
            if !self.world.flickers[index].done {
                index += 1;
                continue;
            }
            let flicker = self.world.flickers.remove(index);
            let mut tank = flicker.tank;
            tank.born_at = self.time;
            if tank.side == TankSide::Player {
                self.shooters.push(Shooter {
                    tank_id: tank.id,
                    timer: 0.0,
                    pending: true,
                });
            }
            self.world.tanks.push(tank);
        }
    }

    /// Counts the bot respawn wait down in real time and spawns it again.
    fn respawn_bot(&mut self, real_delta: f64) {
        let mut spawn = false;
        if let Some(timer) = self.bot_respawn_timer.as_mut() {
            *timer -= real_delta;
            spawn = *timer <= 0.0;
        }
        if spawn {
            self.bot_respawn_timer = None;
            self.spawn_bot();
            tracing::debug!("demo bot respawn queued");
        }
    }

    /// Toggles the pause flag.
    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        tracing::debug!(paused = self.paused, "fire demo toggled");
    }
}

#[cfg(test)]
#[path = "../tests/unit/demo.rs"]
mod tests;
