//! Path execution: follow a spot path by emitting turn and forward intents.

use crate::constants::{BLOCK_DISTANCE_THRESHOLD, BLOCK_TIMEOUT_MS};
use crate::entities::Tank;
use crate::physics::geometry::{get_direction_info, Axis};
use crate::types::{Direction, Input};

use super::env::RelativePosition;
use super::spots::{get_tank_spot, spot_to_tank_pos};

/// Remaining distance at or below which a segment counts as reached; it
/// only absorbs floating-point error.
pub const REACH_EPS: f64 = 0.01;

/// Status of one follower step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowStatus {
    /// Still walking the path.
    Moving,
    /// The whole path was walked.
    Arrived,
    /// No displacement for the block timeout.
    Blocked,
}

/// One step of the follower.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FollowStep {
    /// Movement intent for the driver.
    pub movement: Option<Input>,
    /// Progress of the path.
    pub status: FollowStatus,
}

/// Walks a spot path: collinear spots merge into one segment and every
/// segment is turned to first, then driven with the exact remaining
/// distance. The follower only emits intents; it never moves the tank. It
/// tolerates overshoot as arrival (the driver's 8 px snap removes the error)
/// and detects being blocked by comparing positions between calls.
#[derive(Debug, Clone, PartialEq)]
pub struct PathFollower {
    path: Vec<usize>,
    path_index: usize,
    turning: bool,
    segment_direction: Direction,
    segment_axis: Axis,
    segment_sign: i32,
    segment_target: f64,
    /// Whether the path has been walked.
    pub done: bool,
    block_accumulator: f64,
    last_x: f64,
    last_y: f64,
}

impl Default for PathFollower {
    fn default() -> Self {
        Self {
            path: Vec::new(),
            path_index: 0,
            turning: false,
            segment_direction: Direction::Down,
            segment_axis: Axis::Y,
            segment_sign: 1,
            segment_target: 0.0,
            done: true,
            block_accumulator: 0.0,
            last_x: 0.0,
            last_y: 0.0,
        }
    }
}

/// Reads the coordinate of a tank along an axis.
fn tank_coord(tank: &Tank, axis: Axis) -> f64 {
    match axis {
        Axis::X => tank.x,
        Axis::Y => tank.y,
    }
}

impl PathFollower {
    /// Direction of the current segment when the tank already faces it and
    /// has not reached the target yet; `None` otherwise.
    ///
    /// While it is `Some`, anything blocking ahead lies on the route.
    pub fn advancing(&self, tank: &Tank) -> Option<Direction> {
        if self.done || self.turning || tank.direction != self.segment_direction {
            return None;
        }
        let ahead = (self.segment_target - tank_coord(tank, self.segment_axis))
            * f64::from(self.segment_sign);
        if ahead > REACH_EPS {
            Some(self.segment_direction)
        } else {
            None
        }
    }

    /// Direction of the current segment, possibly not faced yet; `None`
    /// when the path is done.
    pub fn heading(&self) -> Option<Direction> {
        if self.done {
            None
        } else {
            Some(self.segment_direction)
        }
    }

    /// Starts following a path.
    ///
    /// Returns false for a missing or one-spot path; the caller decides
    /// whether to wait or replan. The index starts at the tank's spot when
    /// it is on the path, otherwise at 0.
    pub fn begin(&mut self, tank: &Tank, path: Option<&[usize]>) -> bool {
        let Some(path) = path else {
            return false;
        };
        if path.len() < 2 {
            return false;
        }
        self.path = path.to_vec();
        let spot = get_tank_spot(crate::types::Point {
            x: tank.x,
            y: tank.y,
        });
        self.path_index = self.path.iter().position(|&item| item == spot).unwrap_or(0);
        self.block_accumulator = 0.0;
        self.last_x = tank.x;
        self.last_y = tank.y;
        self.next_segment(tank);
        tracing::trace!(
            path = self.path.len(),
            index = self.path_index,
            "path follower started"
        );
        true
    }

    /// Movement intent of this tick.
    ///
    /// Reports blocked after a continuous timeout without displacement
    /// (freeze excepted), turns towards the segment first, then advances
    /// when the remaining distance is within epsilon.
    pub fn step(&mut self, tank: &Tank, delta: f64) -> FollowStep {
        if self.detect_blocked(tank, delta) {
            return FollowStep {
                movement: None,
                status: FollowStatus::Blocked,
            };
        }
        if self.turning || tank.direction != self.segment_direction {
            self.turning = false;
            return FollowStep {
                movement: Some(Input::Turn {
                    direction: self.segment_direction,
                }),
                status: FollowStatus::Moving,
            };
        }
        let ahead = (self.segment_target - tank_coord(tank, self.segment_axis))
            * f64::from(self.segment_sign);
        if ahead <= REACH_EPS {
            self.next_segment(tank);
            return FollowStep {
                movement: None,
                status: if self.done {
                    FollowStatus::Arrived
                } else {
                    FollowStatus::Moving
                },
            };
        }
        FollowStep {
            movement: Some(Input::Forward {
                max_distance: Some(ahead),
            }),
            status: FollowStatus::Moving,
        }
    }

    /// Advances to the next merged segment.
    fn next_segment(&mut self, tank: &Tank) {
        if self.path.is_empty() || self.path_index >= self.path.len() - 1 {
            self.done = true;
            return;
        }
        let delta_step = self.path[self.path_index + 1] as i64 - self.path[self.path_index] as i64;
        let mut step = 1;
        while self.path_index + step + 1 < self.path.len()
            && self.path[self.path_index + step + 1] as i64
                - self.path[self.path_index + step] as i64
                == delta_step
        {
            step += 1;
        }
        self.path_index += step;
        let target_pos = spot_to_tank_pos(self.path[self.path_index]);
        self.segment_direction = RelativePosition::new(
            crate::types::Point {
                x: tank.x,
                y: tank.y,
            },
            target_pos,
        )
        .primary_direction();
        let (axis, sign) = get_direction_info(self.segment_direction);
        self.segment_axis = axis;
        self.segment_sign = sign;
        self.segment_target = match axis {
            Axis::X => target_pos.x,
            Axis::Y => target_pos.y,
        };
        self.turning = true;
        self.done = false;
    }

    /// Accumulates time without displacement and reports when it times out.
    fn detect_blocked(&mut self, tank: &Tank, delta: f64) -> bool {
        let mut blocked = false;
        if tank.frozen_timeout > 0.0 {
            self.block_accumulator = 0.0;
        } else {
            let moved = (tank.x - self.last_x).abs() + (tank.y - self.last_y).abs();
            self.block_accumulator = if moved <= BLOCK_DISTANCE_THRESHOLD {
                self.block_accumulator + delta
            } else {
                0.0
            };
            if self.block_accumulator >= BLOCK_TIMEOUT_MS {
                self.block_accumulator = 0.0;
                blocked = true;
                tracing::debug!("path follower blocked");
            }
        }
        self.last_x = tank.x;
        self.last_y = tank.y;
        blocked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::spots::N;
    use crate::types::TankSide;

    fn tank(x: f64, y: f64) -> Tank {
        Tank::new(1, TankSide::Bot, x, y)
    }

    fn spot(row: usize, col: usize) -> usize {
        row * N + col
    }

    #[test]
    fn test_default_is_done() {
        let follower = PathFollower::default();
        assert!(follower.done);
        assert_eq!(follower.heading(), None);
    }

    #[test]
    fn test_begin_rejects_short_paths() {
        let mut follower = PathFollower::default();
        let tank = tank(0.0, 0.0);
        assert!(!follower.begin(&tank, None));
        assert!(!follower.begin(&tank, Some(&[spot(1, 1)])));
    }

    #[test]
    fn test_begin_starts_at_tank_spot_or_zero() {
        let mut follower = PathFollower::default();
        let tank = tank(8.0, 0.0);
        let path = [spot(1, 1), spot(1, 2), spot(2, 2)];
        assert!(follower.begin(&tank, Some(&path)));
        assert_eq!(follower.path_index, 2);

        let mut missing = PathFollower::default();
        let far = [spot(5, 5), spot(5, 6)];
        assert!(missing.begin(&tank, Some(&far)));
        assert_eq!(missing.path_index, 1);
    }

    #[test]
    fn test_straight_run_is_merged() {
        let mut follower = PathFollower::default();
        let tank = tank(0.0, 0.0);
        let path = [spot(1, 1), spot(1, 2), spot(1, 3)];
        assert!(follower.begin(&tank, Some(&path)));
        assert_eq!(follower.path_index, 2);
        assert_eq!(follower.segment_direction, Direction::Right);
        assert_eq!(follower.segment_axis, Axis::X);
        assert_eq!(follower.segment_sign, 1);
        assert_eq!(follower.segment_target, 16.0);
        assert!(follower.turning);
    }

    #[test]
    fn test_end_of_path_sets_done() {
        let mut follower = PathFollower::default();
        let tank = tank(16.0, 0.0);
        let path = [spot(1, 1), spot(1, 2)];
        assert!(follower.begin(&tank, Some(&path)));
        assert!(!follower.done);
        follower.next_segment(&tank);
        assert!(follower.done);
    }

    #[test]
    fn test_advancing_requires_facing_and_distance() {
        let mut follower = PathFollower::default();
        let mut tank = tank(0.0, 0.0);
        let path = [spot(1, 1), spot(1, 3)];
        assert!(follower.begin(&tank, Some(&path)));
        assert_eq!(follower.advancing(&tank), None);
        follower.turning = false;
        tank.direction = Direction::Right;
        assert_eq!(follower.advancing(&tank), Some(Direction::Right));
        tank.x = 16.0;
        assert_eq!(follower.advancing(&tank), None);
    }

    #[test]
    fn test_heading_until_done() {
        let mut follower = PathFollower::default();
        let tank = tank(0.0, 0.0);
        assert!(follower.begin(&tank, Some(&[spot(1, 1), spot(1, 2)])));
        assert_eq!(follower.heading(), Some(Direction::Right));
        follower.done = true;
        assert_eq!(follower.heading(), None);
    }

    #[test]
    fn test_step_turns_first_then_moves() {
        let mut follower = PathFollower::default();
        let mut tank = tank(0.0, 0.0);
        assert!(follower.begin(&tank, Some(&[spot(1, 1), spot(1, 3)])));

        let turn = follower.step(&tank, 16.0);
        assert_eq!(
            turn.movement,
            Some(Input::Turn {
                direction: Direction::Right
            })
        );
        assert_eq!(turn.status, FollowStatus::Moving);

        tank.direction = Direction::Right;
        let forward = follower.step(&tank, 16.0);
        assert_eq!(
            forward.movement,
            Some(Input::Forward {
                max_distance: Some(16.0)
            })
        );
        assert_eq!(forward.status, FollowStatus::Moving);
    }

    #[test]
    fn test_step_arrives_and_tolerates_overshoot() {
        let mut follower = PathFollower::default();
        let mut tank = tank(0.0, 0.0);
        assert!(follower.begin(&tank, Some(&[spot(1, 1), spot(1, 2)])));
        tank.direction = Direction::Right;
        follower.turning = false;

        tank.x = 17.0;
        let step = follower.step(&tank, 16.0);
        assert_eq!(step.movement, None);
        assert_eq!(step.status, FollowStatus::Arrived);
    }

    #[test]
    fn test_step_reports_blocked_after_timeout() {
        let mut follower = PathFollower::default();
        let tank = tank(0.0, 0.0);
        assert!(follower.begin(&tank, Some(&[spot(1, 1), spot(1, 3)])));

        let mut blocked = false;
        for _ in 0..13 {
            let step = follower.step(&tank, 16.0);
            if step.status == FollowStatus::Blocked {
                blocked = true;
                break;
            }
        }
        assert!(blocked);
    }

    #[test]
    fn test_displacement_resets_block_accumulator() {
        let mut follower = PathFollower::default();
        let mut tank = tank(0.0, 0.0);
        assert!(follower.begin(&tank, Some(&[spot(1, 1), spot(1, 3)])));
        follower.step(&tank, 100.0);
        tank.x = 5.0;
        follower.step(&tank, 100.0);
        assert_eq!(follower.block_accumulator, 0.0);
    }

    #[test]
    fn test_frozen_tank_resets_block_accumulator() {
        let mut follower = PathFollower::default();
        let mut tank = tank(0.0, 0.0);
        assert!(follower.begin(&tank, Some(&[spot(1, 1), spot(1, 3)])));
        follower.step(&tank, 100.0);
        tank.frozen_timeout = 50.0;
        follower.step(&tank, 200.0);
        assert_eq!(follower.block_accumulator, 0.0);
    }
}
