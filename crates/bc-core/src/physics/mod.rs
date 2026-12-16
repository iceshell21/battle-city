//! Geometry, rectangles and collision math shared by the simulation.

pub mod bullet_collision;
pub mod collision;
pub mod geometry;
pub mod movement;
pub mod rect;

pub use geometry::{
    between, get_direction_info, is_in_field, is_perpendicular, is_vertical, test_collide, Axis,
};
pub use rect::{get_mbr, spread_bullet, BulletMotion, Rect};
