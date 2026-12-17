//! Bullet integration, collision gathering and settlement.

use crate::constants::{BLOCK_SIZE, BULLET_SIZE, FIELD_SIZE, STEEL_POWER};
use crate::entities::{Bullet, Explosion, ExplosionKind};
use crate::map::TerrainMap;
use crate::physics::bullet_collision::{
    border_collision_rect, explosion_pos_from_rects, get_bullet_collision,
};
use crate::physics::geometry::{get_direction_info, test_collide, Axis};
use crate::physics::rect::{bullet_mbr, spread_bullet, Rect};
use crate::types::{AudioPort, Point, SoundName, TankSide};
use crate::world::BattleWorld;

/// One bullet hit on a tank, reported for damage resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TankHit {
    /// Identity of the bullet that hit.
    pub bullet_id: u64,
    /// Identity of the hit tank.
    pub tank_id: u64,
}

/// Everything one bullet update produced.
#[derive(Debug, Default)]
pub struct BulletTickResult {
    /// Bot tank ids whose bullets hit the eagle or its guard wall.
    pub base_hitters: Vec<u64>,
    /// Bullet-to-tank hits in bullet order.
    pub tank_hits: Vec<TankHit>,
}

/// Collision data accumulated by one bullet during one tick.
#[derive(Debug, Default)]
struct BulletCollisions {
    /// Rects of the hit obstacles, used to place the explosion.
    rects: Vec<Rect>,
    /// Whether the bullet explodes (entity obstacle hit; pure bullet pairs do not).
    explode: bool,
    /// Whether anything was hit at all; any hit destroys the bullet.
    any: bool,
    /// Whether a brick was hit.
    hit_brick: bool,
    /// Whether steel was hit.
    hit_steel: bool,
    /// Whether the field border was hit.
    hit_border: bool,
    /// Position at the earliest bullet-vs-bullet contact; later travel is ignored.
    stop: Option<Point>,
}

/// Moves every bullet one step and records its previous position.
///
/// No collision is tested here: the swept minimum bounding rectangle of the
/// previous and current positions is used afterwards. Newly fired bullets
/// are already in the list and therefore move a full step in their birth
/// tick.
pub fn integrate_bullets(bullets: &mut [Bullet], delta: f64) {
    for bullet in bullets {
        bullet.last_x = bullet.x;
        bullet.last_y = bullet.y;
        let (axis, sign) = get_direction_info(bullet.direction);
        let distance = sign as f64 * bullet.speed * delta;
        match axis {
            Axis::X => bullet.x += distance,
            Axis::Y => bullet.y += distance,
        }
    }
}

/// 32x32 rectangle centered on the eagle, the brick ring that protects it.
pub fn eagle_guard(terrain: &TerrainMap) -> Option<Rect> {
    terrain.eagle().map(|eagle| {
        let ring = BLOCK_SIZE / 2.0;
        Rect::new(
            eagle.x - ring,
            eagle.y - ring,
            BLOCK_SIZE + 2.0 * ring,
            BLOCK_SIZE + 2.0 * ring,
        )
    })
}

/// Keeps the stop point closer to the bullet's previous position.
///
/// Distances are compared with a strict less-than, so ties keep the point
/// recorded first.
fn keep_earlier(bullet: &Bullet, current: Option<Point>, point: Point) -> Option<Point> {
    let travelled = |candidate: Point| {
        (candidate.x - bullet.last_x).abs() + (candidate.y - bullet.last_y).abs()
    };
    match current {
        Some(stop) if travelled(stop) <= travelled(point) => Some(stop),
        _ => Some(point),
    }
}

/// Tests every bullet pair and truncates colliding trajectories.
///
/// Returns one collision record per bullet, in bullet order.
fn resolve_bullet_collisions(bullets: &mut [Bullet], delta: f64) -> Vec<BulletCollisions> {
    let mut collisions: Vec<BulletCollisions> = (0..bullets.len())
        .map(|_| BulletCollisions::default())
        .collect();

    for i in 0..bullets.len() {
        for j in (i + 1)..bullets.len() {
            let first = bullets[i].motion();
            let second = bullets[j].motion();
            if let Some([p1, p2]) = get_bullet_collision(&first, &second, delta) {
                collisions[i].any = true;
                collisions[j].any = true;
                collisions[i].rects.push(Rect::new(p1.x, p1.y, 0.0, 0.0));
                collisions[j].rects.push(Rect::new(p2.x, p2.y, 0.0, 0.0));
                collisions[i].stop = keep_earlier(&bullets[i], collisions[i].stop, p1);
                collisions[j].stop = keep_earlier(&bullets[j], collisions[j].stop, p2);
                tracing::trace!(
                    first = bullets[i].id,
                    second = bullets[j].id,
                    "bullet pair collided"
                );
            }
        }
    }

    for (bullet, collision) in bullets.iter_mut().zip(collisions.iter()) {
        if let Some(stop) = collision.stop {
            bullet.x = stop.x;
            bullet.y = stop.y;
        }
    }

    collisions
}

impl BattleWorld {
    /// Advances all bullets by one tick and resolves their collisions.
    pub fn update_bullets(&mut self, delta: f64, audio: &mut dyn AudioPort) -> BulletTickResult {
        let mut result = BulletTickResult::default();
        if self.bullets.is_empty() {
            return result;
        }

        integrate_bullets(&mut self.bullets, delta);
        let mut collisions = resolve_bullet_collisions(&mut self.bullets, delta);
        self.gather_obstacle_collisions(&mut collisions, &mut result.tank_hits);
        self.settle_bullets(&collisions, &mut result, audio);
        result
    }

    /// Collects eagle, terrain, border and tank collisions per bullet.
    fn gather_obstacle_collisions(
        &self,
        collisions: &mut [BulletCollisions],
        tank_hits: &mut Vec<TankHit>,
    ) {
        if let Some(eagle) = self.terrain.eagle() {
            if !self.terrain.eagle_broken() {
                let eagle_box = Rect::new(eagle.x, eagle.y, BLOCK_SIZE, BLOCK_SIZE);
                for (index, bullet) in self.bullets.iter().enumerate() {
                    if test_collide(eagle_box, bullet_mbr(&bullet.motion()), 0.0) {
                        collisions[index].any = true;
                        collisions[index].explode = true;
                        collisions[index].rects.push(eagle_box);
                        tracing::trace!(bullet = bullet.id, "bullet hit eagle");
                    }
                }
            }
        }

        for (index, bullet) in self.bullets.iter().enumerate() {
            let mbr = bullet_mbr(&bullet.motion());
            let collision = &mut collisions[index];

            for brick in self.terrain.brick_indices_in(mbr) {
                collision.any = true;
                collision.explode = true;
                collision.hit_brick = true;
                collision.rects.push(TerrainMap::brick_rect_at(brick));
            }
            for steel in self.terrain.steel_indices_in(mbr) {
                collision.any = true;
                collision.explode = true;
                collision.hit_steel = true;
                collision.rects.push(TerrainMap::steel_rect_at(steel));
            }

            if bullet.x <= 0.0
                || bullet.x + BULLET_SIZE >= FIELD_SIZE
                || bullet.y <= 0.0
                || bullet.y + BULLET_SIZE >= FIELD_SIZE
            {
                collision.any = true;
                collision.explode = true;
                collision.hit_border = true;
                collision.rects.push(border_collision_rect(FIELD_SIZE));
            }

            for tank in &self.tanks {
                if !tank.alive || tank.id == bullet.tank_id {
                    continue;
                }
                if !test_collide(tank.rect(), mbr, -0.02) {
                    continue;
                }
                if bullet.side == TankSide::Bot && tank.side == TankSide::Bot {
                    continue;
                }
                collision.any = true;
                if tank.side == TankSide::Player && tank.helmet_duration > 0.0 {
                    tracing::trace!(bullet = bullet.id, tank = tank.id, "helmet blocked bullet");
                    break;
                }
                collision.explode = true;
                collision.rects.push(tank.rect());
                tank_hits.push(TankHit {
                    bullet_id: bullet.id,
                    tank_id: tank.id,
                });
                tracing::trace!(bullet = bullet.id, tank = tank.id, "bullet hit tank");
                break;
            }
        }
    }

    /// Destroys colliding bullets, places explosions and breaks terrain.
    fn settle_bullets(
        &mut self,
        collisions: &[BulletCollisions],
        result: &mut BulletTickResult,
        audio: &mut dyn AudioPort,
    ) {
        let guard = eagle_guard(&self.terrain);

        for index in 0..self.bullets.len() {
            if !collisions[index].any {
                continue;
            }
            self.bullets[index].dead = true;

            if !collisions[index].explode {
                continue;
            }

            let position =
                explosion_pos_from_rects(&self.bullets[index].motion(), &collisions[index].rects);
            self.bullets[index].x = position.x;
            self.bullets[index].y = position.y;

            let explosion_id = self.explosion_ids.next_id();
            self.explosions.push(Explosion::new(
                explosion_id,
                Point {
                    x: position.x + 2.0,
                    y: position.y + 2.0,
                },
                ExplosionKind::Small,
            ));

            let (spread, power, side, tank_id) = {
                let bullet = &self.bullets[index];
                (
                    spread_bullet(bullet.rect(), bullet.direction),
                    bullet.power,
                    bullet.side,
                    bullet.tank_id,
                )
            };

            let bricks = self.terrain.brick_indices_in(spread);
            let hits_guard = guard.is_some_and(|guard_rect| {
                bricks
                    .iter()
                    .any(|&brick| test_collide(guard_rect, TerrainMap::brick_rect_at(brick), -0.01))
            });
            self.terrain.remove_bricks(&bricks);
            if power >= STEEL_POWER {
                let steels = self.terrain.steel_indices_in(spread);
                self.terrain.remove_steels(&steels);
            }

            let mut hits_eagle = false;
            if let Some(eagle) = self.terrain.eagle() {
                if !self.terrain.eagle_broken()
                    && test_collide(
                        Rect::new(eagle.x, eagle.y, BLOCK_SIZE, BLOCK_SIZE),
                        spread,
                        0.0,
                    )
                {
                    self.terrain.destroy_eagle();
                    hits_eagle = true;
                }
            }
            if side == TankSide::Bot && (hits_guard || hits_eagle) {
                result.base_hitters.push(tank_id);
            }

            if side == TankSide::Player {
                if collisions[index].hit_steel || collisions[index].hit_border {
                    audio.play(SoundName::BulletHit1);
                } else if collisions[index].hit_brick {
                    audio.play(SoundName::BulletHit2);
                }
            }

            tracing::debug!(
                bullet = self.bullets[index].id,
                x = position.x,
                y = position.y,
                "bullet destroyed"
            );
        }

        self.bullets.retain(|bullet| !bullet.dead);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::BulletInit;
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
}
