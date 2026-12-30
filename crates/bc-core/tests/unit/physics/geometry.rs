use super::*;

#[test]
fn test_between_is_inclusive() {
    assert!(between(0.0, 0.0, 10.0, 0.0));
    assert!(between(0.0, 10.0, 10.0, 0.0));
    assert!(!between(0.0, 10.1, 10.0, 0.0));
    assert!(between(0.0, 10.1, 10.0, 0.2));
    assert!(!between(0.0, -0.1, 10.0, 0.0));
}

#[test]
fn test_collide_is_inclusive_at_zero_threshold() {
    let a = Rect::new(0.0, 0.0, 16.0, 16.0);
    let touching = Rect::new(16.0, 0.0, 16.0, 16.0);
    assert!(test_collide(a, touching, 0.0));
    assert!(!test_collide(a, touching, -0.01));
    let overlapping = Rect::new(15.98, 0.0, 16.0, 16.0);
    assert!(test_collide(a, overlapping, -0.01));
    let inner = Rect::new(8.0, 8.0, 4.0, 4.0);
    assert!(test_collide(a, inner, -0.01));
    let apart = Rect::new(17.0, 0.0, 16.0, 16.0);
    assert!(!test_collide(a, apart, 0.0));
}

#[test]
fn test_field_bounds_include_edges() {
    assert!(is_in_field(Rect::new(0.0, 0.0, 16.0, 16.0)));
    assert!(is_in_field(Rect::new(192.0, 192.0, 16.0, 16.0)));
    assert!(!is_in_field(Rect::new(193.0, 0.0, 16.0, 16.0)));
    assert!(!is_in_field(Rect::new(-1.0, 0.0, 16.0, 16.0)));
}

#[test]
fn test_rounds_alignment_helpers_to_eight_pixels() {
    assert_eq!(round8(12.0), 16.0);
    assert_eq!(round8(11.0), 8.0);
    assert_eq!(floor8(12.0), 8.0);
    assert_eq!(ceil8(12.0), 16.0);
}

#[test]
fn test_snaps_to_grid_with_javascript_rounding() {
    assert_eq!(round8(3.9), 0.0);
    assert_eq!(round8(4.0), 8.0);
    assert_eq!(round8(12.0), 16.0);
    assert_eq!(round8(-4.0), 0.0);
    assert_eq!(floor8(15.9), 8.0);
    assert_eq!(ceil8(8.1), 16.0);
}

#[test]
fn test_rounds_three_decimals_with_javascript_ties() {
    assert_eq!(round3(1.23456), 1.235);
    assert_eq!(round3(2.5), 2.5);
    assert_eq!(round3(0.0625), 0.063);
    assert_eq!(round3(-0.0625), -0.062);
    assert_eq!(round3(0.0), 0.0);
}

#[test]
fn test_perpendicular_directions() {
    assert!(is_perpendicular(Direction::Up, Direction::Left));
    assert!(is_perpendicular(Direction::Right, Direction::Down));
    assert!(!is_perpendicular(Direction::Up, Direction::Down));
    assert!(!is_perpendicular(Direction::Left, Direction::Right));
}

#[test]
fn test_direction_axis_and_sign() {
    assert_eq!(get_direction_info(Direction::Up), (Axis::Y, -1));
    assert_eq!(get_direction_info(Direction::Down), (Axis::Y, 1));
    assert_eq!(get_direction_info(Direction::Left), (Axis::X, -1));
    assert_eq!(get_direction_info(Direction::Right), (Axis::X, 1));
}
