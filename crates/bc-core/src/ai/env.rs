//! Environment perception of a bot: relative positions, barriers and the
//! probabilistic fire decision.

use crate::constants::{BLOCK_SIZE, BRICK_SIZE, FIELD_SIZE, RIVER_SIZE, STEEL_SIZE, TANK_SIZE};
use crate::entities::Tank;
use crate::map::TerrainMap;
use crate::physics::geometry::{get_direction_info, Axis};
use crate::physics::rect::Rect;
use crate::types::{Direction, Point, TankSide};

/// Kind of the nearest barrier in one direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarrierType {
    /// Field border.
    Border,
    /// Steel block.
    Steel,
    /// River.
    River,
    /// Brick block.
    Brick,
}

/// Nearest barrier in one direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarrierInfo {
    /// What kind of barrier it is.
    pub kind: BarrierType,
    /// Distance in pixels from the tank to the barrier.
    pub length: f64,
}

/// Barriers of the four directions, built in up, down, left, right order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarrierByDirection {
    /// Barrier above.
    pub up: BarrierInfo,
    /// Barrier below.
    pub down: BarrierInfo,
    /// Barrier to the left.
    pub left: BarrierInfo,
    /// Barrier to the right.
    pub right: BarrierInfo,
}

impl BarrierByDirection {
    /// Barrier in one direction.
    pub fn get(&self, direction: Direction) -> BarrierInfo {
        match direction {
            Direction::Up => self.up,
            Direction::Down => self.down,
            Direction::Left => self.left,
            Direction::Right => self.right,
        }
    }
}

/// Forward distance and perpendicular offset to a target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForwardInfo {
    /// Distance along the direction; negative means the target is behind.
    pub length: f64,
    /// Perpendicular distance to the target's line.
    pub offset: f64,
}

/// Position of an object relative to a subject, both top-left corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativePosition {
    /// Horizontal difference `object.x - subject.x`.
    pub dx: f64,
    /// Vertical difference `object.y - subject.y`.
    pub dy: f64,
    /// Absolute horizontal difference.
    pub absdx: f64,
    /// Absolute vertical difference.
    pub absdy: f64,
}

impl RelativePosition {
    /// Computes the relative position of two points.
    pub fn new(subject: Point, object: Point) -> Self {
        let dx = object.x - subject.x;
        let dy = object.y - subject.y;
        Self {
            dx,
            dy,
            absdx: dx.abs(),
            absdy: dy.abs(),
        }
    }

    /// Dominant direction towards the object; ties go vertical, zero is up.
    pub fn primary_direction(&self) -> Direction {
        if self.absdx > self.absdy {
            if self.dx > 0.0 {
                Direction::Right
            } else {
                Direction::Left
            }
        } else if self.dy > 0.0 {
            Direction::Down
        } else {
            Direction::Up
        }
    }

    /// Forward distance and perpendicular offset along a direction.
    pub fn forward_info(&self, direction: Direction) -> ForwardInfo {
        match direction {
            Direction::Left => ForwardInfo {
                length: -self.dx,
                offset: self.absdy,
            },
            Direction::Right => ForwardInfo {
                length: self.dx,
                offset: self.absdy,
            },
            Direction::Up => ForwardInfo {
                length: -self.dy,
                offset: self.absdx,
            },
            Direction::Down => ForwardInfo {
                length: self.dy,
                offset: self.absdx,
            },
        }
    }
}

/// Fire probability when the eagle is ahead at a given distance.
pub fn eagle_threshold(length: f64) -> f64 {
    if length < 0.0 {
        0.1
    } else if length <= 6.0 * BLOCK_SIZE {
        0.6
    } else {
        0.0
    }
}

/// Fire probability when a player tank is ahead at a given distance.
pub fn player_tank_threshold(length: f64) -> f64 {
    if length < 0.0 {
        0.1
    } else if length <= 6.0 * BLOCK_SIZE {
        0.5
    } else {
        0.0
    }
}

/// Fire probability against a destroyable barrier at a given distance.
pub fn destroyable_threshold(length: f64) -> f64 {
    0.6 - length / 300.0
}

/// Baseline fire probability when nothing is targeted.
pub fn idle_threshold() -> f64 {
    0.05
}

/// Environment snapshot of one bot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TankEnv {
    /// Position of the eagle, when the stage has one.
    pub eagle: Option<RelativePosition>,
    /// Position of the nearest alive player tank.
    pub nearest_player: Option<RelativePosition>,
    /// Nearest barrier in every direction.
    pub barrier: BarrierByDirection,
}

/// The tank rectangle shrunk by 0.16 px per side and moved along an axis.
fn moved_tank_rect(tank: &Tank, axis: Axis, amount: f64) -> Rect {
    let shrink = 0.16;
    let mut rect = Rect::new(
        tank.x + shrink,
        tank.y + shrink,
        TANK_SIZE - 2.0 * shrink,
        TANK_SIZE - 2.0 * shrink,
    );
    match axis {
        Axis::X => rect.x += amount,
        Axis::Y => rect.y += amount,
    }
    rect
}

/// Quantized distance from a tank to the first colliding cell ahead.
///
/// Samples the shrunk tank rectangle in `size` px increments for at most 63
/// steps. Leaving the field or never colliding returns infinity; a hit
/// returns the distance one sample before the obstacle.
pub fn ahead_length(
    tank: &Tank,
    direction: Direction,
    size: f64,
    has_cell: impl Fn(Rect) -> bool,
) -> f64 {
    let (axis, sign) = get_direction_info(direction);
    for step in 1..64 {
        let rect = moved_tank_rect(tank, axis, f64::from(sign) * step as f64 * size);
        if rect.x + rect.width <= 0.0
            || rect.x >= FIELD_SIZE
            || rect.y + rect.height <= 0.0
            || rect.y >= FIELD_SIZE
        {
            return f64::INFINITY;
        }
        if has_cell(rect) {
            return (step - 1) as f64 * size;
        }
    }
    f64::INFINITY
}

/// Nearest barrier in one direction, classified by kind.
///
/// Brick is sampled every 4 px, steel every 8 px and river every 16 px with
/// threshold -0.02. With nothing ahead the distance to the field border is
/// returned. Ties favor steel over river and brick, and river over brick.
pub fn look_ahead(terrain: &TerrainMap, tank: &Tank, direction: Direction) -> BarrierInfo {
    let brick_length = ahead_length(tank, direction, BRICK_SIZE, |rect| {
        !terrain.brick_indices_in(rect).is_empty()
    });
    let steel_length = ahead_length(tank, direction, STEEL_SIZE, |rect| {
        !terrain.steel_indices_in(rect).is_empty()
    });
    let river_length = ahead_length(tank, direction, RIVER_SIZE, |rect| {
        terrain.collide_river(rect, -0.02)
    });

    if brick_length.is_infinite() && steel_length.is_infinite() && river_length.is_infinite() {
        let border = match direction {
            Direction::Up => tank.y,
            Direction::Down => FIELD_SIZE - tank.y - TANK_SIZE,
            Direction::Left => tank.x,
            Direction::Right => FIELD_SIZE - tank.x - TANK_SIZE,
        };
        return BarrierInfo {
            kind: BarrierType::Border,
            length: border,
        };
    }
    if steel_length <= brick_length && steel_length <= river_length {
        BarrierInfo {
            kind: BarrierType::Steel,
            length: steel_length,
        }
    } else if river_length <= brick_length {
        BarrierInfo {
            kind: BarrierType::River,
            length: river_length,
        }
    } else {
        BarrierInfo {
            kind: BarrierType::Brick,
            length: brick_length,
        }
    }
}

/// Collects the eagle and nearest-player relative positions plus the four
/// barriers of a bot.
///
/// The nearest player is the alive player-side tank with the smallest
/// Manhattan distance on top-left coordinates; strict comparison keeps the
/// first tank in array order on ties.
pub fn get_env(terrain: &TerrainMap, tanks: &[Tank], tank: &Tank) -> TankEnv {
    let eagle = terrain.eagle().map(|eagle| {
        RelativePosition::new(
            Point {
                x: tank.x,
                y: tank.y,
            },
            eagle,
        )
    });

    let mut nearest: Option<&Tank> = None;
    let mut min_distance = f64::INFINITY;
    for candidate in tanks {
        if candidate.side == TankSide::Player && candidate.alive {
            let distance = (candidate.x - tank.x).abs() + (candidate.y - tank.y).abs();
            if distance < min_distance {
                min_distance = distance;
                nearest = Some(candidate);
            }
        }
    }
    let nearest_player = nearest.map(|nearest| {
        RelativePosition::new(
            Point {
                x: tank.x,
                y: tank.y,
            },
            Point {
                x: nearest.x,
                y: nearest.y,
            },
        )
    });

    TankEnv {
        eagle,
        nearest_player,
        barrier: BarrierByDirection {
            up: look_ahead(terrain, tank, Direction::Up),
            down: look_ahead(terrain, tank, Direction::Down),
            left: look_ahead(terrain, tank, Direction::Left),
            right: look_ahead(terrain, tank, Direction::Right),
        },
    }
}

/// Probabilistic fire decision.
///
/// Draws exactly one random number and returns true on the first matching
/// rule: destroyable brick ahead, eagle roughly ahead, player roughly ahead,
/// or the idle chance.
pub fn determine_fire(tank: &Tank, env: &TankEnv, random: &mut dyn FnMut() -> f64) -> bool {
    let value = random();
    let ahead = env.barrier.get(tank.direction);

    if ahead.kind == BarrierType::Brick && value < destroyable_threshold(ahead.length) {
        return true;
    }
    if let Some(eagle) = env.eagle {
        let info = eagle.forward_info(tank.direction);
        if info.offset <= 8.0 && value < eagle_threshold(info.length) {
            return true;
        }
    }
    if let Some(player) = env.nearest_player {
        let info = player.forward_info(tank.direction);
        if info.offset <= 8.0 && value < player_tank_threshold(info.length) {
            return true;
        }
    }
    value < idle_threshold()
}

#[cfg(test)]
mod tests {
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
}
