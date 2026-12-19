//! Bullet integration, collision gathering and settlement.

use crate::ai::lane::eagle_guard;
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
    /// Side that fired the bullet, copied before compaction.
    pub side: TankSide,
    /// Identity of the firing tank, copied before compaction.
    pub shooter_id: u64,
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
                    side: bullet.side,
                    shooter_id: bullet.tank_id,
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
#[path = "../../tests/unit/systems/bullet.rs"]
mod tests;
