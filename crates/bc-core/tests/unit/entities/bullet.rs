use super::*;

fn init(direction: Direction, x: f64, y: f64) -> BulletInit {
    BulletInit {
        side: TankSide::Player,
        tank_id: 5,
        direction,
        speed: 0.12,
        power: 1,
        x,
        y,
    }
}

#[test]
fn test_initializes_last_position_to_spawn() {
    let bullet = Bullet::new(1, init(Direction::Right, 30.0, 40.0));
    assert_eq!((bullet.last_x, bullet.last_y), (30.0, 40.0));
    assert!(!bullet.dead);
}

#[test]
fn test_rects_are_three_square() {
    let mut bullet = Bullet::new(1, init(Direction::Up, 10.0, 20.0));
    bullet.last_x = 10.0;
    bullet.last_y = 25.0;
    assert_eq!(bullet.rect(), Rect::new(10.0, 20.0, 3.0, 3.0));
    assert_eq!(bullet.last_rect(), Rect::new(10.0, 25.0, 3.0, 3.0));
}

#[test]
fn test_motion_mirrors_position_and_speed() {
    let bullet = Bullet::new(3, init(Direction::Left, 50.0, 60.0));
    let motion = bullet.motion();
    assert_eq!(motion.x, 50.0);
    assert_eq!(motion.y, 60.0);
    assert_eq!(motion.direction, Direction::Left);
    assert_eq!(motion.speed, 0.12);
}
