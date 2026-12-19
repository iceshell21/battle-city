use super::*;

#[test]
fn test_defaults_per_side() {
    let player = Tank::new(1, TankSide::Player, 64.0, 192.0);
    assert_eq!(player.color, TankColor::Yellow);
    let bot = Tank::new(2, TankSide::Bot, 96.0, 0.0);
    assert_eq!(bot.color, TankColor::Silver);

    for tank in [player, bot] {
        assert_eq!(tank.level, TankLevel::Basic);
        assert_eq!(tank.direction, Direction::Up);
        assert!(!tank.moving);
        assert_eq!(tank.hp, 1);
        assert!(tank.alive);
        assert_eq!(tank.rx, tank.x);
        assert_eq!(tank.ry, tank.y);
        assert_eq!(tank.slide, 0.0);
        assert_eq!(tank.frozen_timeout, 0.0);
        assert_eq!(tank.cooldown, 0.0);
        assert_eq!(tank.helmet_duration, 0.0);
        assert!(tank.visible);
        assert!(!tank.with_power_up);
        assert_eq!(tank.born_at, 0.0);
    }
}

#[test]
fn test_rect_covers_tank_size() {
    let tank = Tank::new(1, TankSide::Player, 10.0, 20.0);
    assert_eq!(tank.rect(), Rect::new(10.0, 20.0, 16.0, 16.0));
}

#[test]
fn test_reserved_rect_follows_reserved_point() {
    let mut tank = Tank::new(1, TankSide::Player, 10.0, 20.0);
    tank.rx = 16.0;
    tank.ry = 24.0;
    assert_eq!(tank.reserved_rect(), Rect::new(16.0, 24.0, 16.0, 16.0));
}

#[test]
fn test_occupancy_exposes_collision_view() {
    let mut tank = Tank::new(7, TankSide::Bot, 32.0, 48.0);
    tank.direction = Direction::Left;
    let occupancy = tank.occupancy();
    assert_eq!(occupancy.id, 7);
    assert_eq!(occupancy.direction, Direction::Left);
    assert_eq!(occupancy.rect, Rect::new(32.0, 48.0, 16.0, 16.0));
    assert!(occupancy.alive);
}
