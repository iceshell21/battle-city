use super::*;

#[test]
fn test_rejects_far_bullets() {
    let b1 = BulletMotion::new(10.0, 40.0, 10.0, 41.0, Direction::Up, 0.12);
    let b2 = BulletMotion::new(100.0, 40.0, 100.0, 41.0, Direction::Down, 0.12);
    assert_eq!(get_bullet_collision(&b1, &b2, 100.0), None);
}

#[test]
fn test_returns_contact_points_for_closing_bullets() {
    let b1 = BulletMotion::new(10.0, 40.0, 10.0, 50.0, Direction::Up, 0.12);
    let b2 = BulletMotion::new(10.0, 45.0, 10.0, 35.0, Direction::Down, 0.12);
    let points = get_bullet_collision(&b1, &b2, 100.0).expect("bullets collide");
    assert!(points[0].y <= points[1].y + 3.0);
}

#[test]
fn test_ignores_parallel_bullets() {
    let first = BulletMotion::new(10.0, 100.0, 10.0, 102.0, Direction::Up, 0.12);
    let second = BulletMotion::new(12.0, 100.0, 12.0, 102.0, Direction::Up, 0.24);
    assert_eq!(get_bullet_collision(&first, &second, 17.0), None);
}

#[test]
fn test_detects_opposite_bullets() {
    let player = BulletMotion::new(10.0, 10.0, 10.0, 16.0, Direction::Up, 0.12);
    let bot = BulletMotion::new(10.0, 13.0, 10.0, 7.0, Direction::Down, 0.12);
    assert!(get_bullet_collision(&player, &bot, 33.0).is_some());
}

#[test]
fn test_places_explosion_flush_with_border() {
    let border = border_collision_rect(208.0);
    let right = BulletMotion::new(200.0, 50.0, 199.0, 50.0, Direction::Right, 0.12);
    assert_eq!(
        explosion_pos_from_rects(&right, &[border]),
        Point { x: 205.0, y: 50.0 }
    );
    let left = BulletMotion::new(3.0, 50.0, 4.0, 50.0, Direction::Left, 0.12);
    assert_eq!(
        explosion_pos_from_rects(&left, &[border]),
        Point { x: 0.0, y: 50.0 }
    );
    let up = BulletMotion::new(50.0, 3.0, 50.0, 4.0, Direction::Up, 0.12);
    assert_eq!(
        explosion_pos_from_rects(&up, &[border]),
        Point { x: 50.0, y: 0.0 }
    );
    let down = BulletMotion::new(50.0, 200.0, 50.0, 199.0, Direction::Down, 0.12);
    assert_eq!(
        explosion_pos_from_rects(&down, &[border]),
        Point { x: 50.0, y: 205.0 }
    );
}
