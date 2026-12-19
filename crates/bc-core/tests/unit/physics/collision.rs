use super::*;

#[test]
fn test_parallel_bullets_never_meet() {
    let b1 = BulletMotion::new(10.0, 40.0, 10.0, 50.0, Direction::Up, 0.12);
    let b2 = BulletMotion::new(10.0, 60.0, 10.0, 70.0, Direction::Up, 0.12);
    let time = calculate_hit_time(&b1, &b2);
    assert!(time < 0.0 || !time.is_finite());
}

#[test]
fn test_opposite_bullets_meet() {
    let b1 = BulletMotion::new(10.0, 60.0, 10.0, 70.0, Direction::Up, 0.12);
    let b2 = BulletMotion::new(10.0, 40.0, 10.0, 30.0, Direction::Down, 0.12);
    let time = calculate_hit_time(&b1, &b2);
    assert!(time > 0.0);
    assert!(time.is_finite());
}

#[test]
fn test_perpendicular_bullets_cross() {
    let b1 = BulletMotion::new(30.0, 40.0, 30.0, 50.0, Direction::Up, 0.12);
    let b2 = BulletMotion::new(40.0, 20.0, 50.0, 20.0, Direction::Left, 0.12);
    let time = calculate_hit_time(&b1, &b2);
    assert!(time.is_finite());
    assert!(time > -2.0);
}

#[test]
fn test_moves_along_direction() {
    let bullet = BulletMotion::new(10.0, 40.0, 10.0, 50.0, Direction::Up, 0.1);
    let point = move_from_last(&bullet, 20.0);
    assert_eq!(point, Point { x: 10.0, y: 48.0 });
    let right = BulletMotion::new(10.0, 40.0, 5.0, 40.0, Direction::Right, 0.1);
    assert_eq!(move_from_last(&right, 10.0), Point { x: 6.0, y: 40.0 });
}
