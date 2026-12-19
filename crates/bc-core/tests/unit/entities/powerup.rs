use super::*;

#[test]
fn test_pickup_rect_is_centered_eight_square() {
    let power_up = PowerUp::new(1, PowerUpName::Star, 64.0, 96.0);
    assert_eq!(power_up.pickup_rect(), Rect::new(68.0, 100.0, 8.0, 8.0));
}

#[test]
fn test_starts_visible_and_alive() {
    let power_up = PowerUp::new(2, PowerUpName::Grenade, 0.0, 0.0);
    assert!(power_up.visible);
    assert!(!power_up.dead);
    assert_eq!(power_up.blink_timer, 0.0);
}
