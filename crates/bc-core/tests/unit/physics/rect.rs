use super::*;

#[test]
fn test_bounds_rectangles() {
    let mbr = get_mbr(&[
        Rect::new(10.0, 4.0, 3.0, 3.0),
        Rect::new(2.0, 8.0, 4.0, 2.0),
    ]);
    assert_eq!(mbr, Rect::new(2.0, 4.0, 11.0, 6.0));
}

#[test]
fn test_computes_minimum_bounding_rectangle() {
    let mbr = get_mbr(&[
        Rect::new(0.0, 0.0, 3.0, 3.0),
        Rect::new(10.0, 5.0, 3.0, 3.0),
    ]);
    assert_eq!(mbr, Rect::new(0.0, 0.0, 13.0, 8.0));
}

#[test]
fn test_expands_bullet_hitbox_perpendicular_to_travel() {
    let spread = spread_bullet(Rect::new(10.0, 10.0, 3.0, 3.0), Direction::Up);
    assert!(spread.width > 3.0);
}

#[test]
fn test_bounds_nothing_to_degenerate_rect() {
    let mbr = get_mbr(&[]);
    assert_eq!(mbr.x, f64::INFINITY);
    assert_eq!(mbr.width, f64::NEG_INFINITY);
}

#[test]
fn test_sweeps_bullet_mbr() {
    let bullet = BulletMotion::new(10.0, 40.0, 10.0, 50.0, Direction::Up, 0.12);
    let mbr = bullet_mbr(&bullet);
    assert_eq!(mbr, Rect::new(10.0, 40.0, 3.0, 13.0));
}

#[test]
fn test_spreads_perpendicular_to_flight() {
    let rect = Rect::new(100.0, 100.0, 3.0, 3.0);
    let vertical = spread_bullet(rect, Direction::Up);
    assert_eq!(vertical.x, 100.0 - 4.01);
    assert_eq!(vertical.width, 3.0 + 8.02);
    assert_eq!(vertical.y, 100.0 - 0.01);
    assert_eq!(vertical.height, 3.01);
    let horizontal = spread_bullet(rect, Direction::Left);
    assert_eq!(horizontal.y, 100.0 - 4.01);
    assert_eq!(horizontal.height, 3.0 + 8.02);
}

#[test]
fn test_rotates_clockwise_to_up() {
    let bullet = BulletMotion::new(4.0, 10.0, 4.0, 20.0, Direction::Left, 0.2);
    let rotated = bullet.rotated();
    assert_eq!(rotated.direction, Direction::Up);
    assert_eq!(rotated.x, -10.0);
    assert_eq!(rotated.y, 4.0);
    assert_eq!(rotated.last_x, -20.0);
    assert_eq!(rotated.last_y, 4.0);
    assert_eq!(rotated.speed, 0.2);
}
