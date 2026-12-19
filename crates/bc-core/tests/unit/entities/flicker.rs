use super::*;
use crate::constants::BOT_FLICKER_DURATION;
use crate::types::{TankColor, TankSide};

fn flicker(speed: f64) -> Flicker {
    let tank = Tank::new(1, TankSide::Bot, 32.0, 48.0);
    Flicker::with_speed(1, tank, speed)
}

#[test]
fn test_timeline_totals_thirty_seven_frames() {
    let total: f64 = TIMELINE.iter().map(|(_, duration)| duration).sum();
    assert_eq!(total, FLICKER_DURATION);
    assert!((FLICKER_DURATION - frame(37)).abs() < 1e-9);
}

#[test]
fn test_shape_sequence_at_boundaries() {
    let mut flicker = flicker(1.0);
    let expected = [
        FlickerShape::Three,
        FlickerShape::Two,
        FlickerShape::One,
        FlickerShape::Zero,
        FlickerShape::One,
        FlickerShape::Two,
        FlickerShape::Three,
        FlickerShape::Two,
        FlickerShape::One,
        FlickerShape::Zero,
        FlickerShape::One,
        FlickerShape::Two,
        FlickerShape::Three,
    ];
    for shape in expected {
        assert_eq!(flicker.shape(), shape);
        flicker.advance(frame(3));
    }
}

#[test]
fn test_speed_stretches_duration() {
    let mut player = flicker(1.0);
    player.advance(FLICKER_DURATION - 1.0);
    assert!(!player.done);
    player.advance(2.0);
    assert!(player.done);

    let speed = speed_for_duration(BOT_FLICKER_DURATION);
    let mut bot = flicker(speed);
    bot.advance(BOT_FLICKER_DURATION - 1.0);
    assert!(!bot.done);
    bot.advance(2.0);
    assert!(bot.done);
}

#[test]
fn test_speed_changes_shape_phase() {
    let speed = speed_for_duration(BOT_FLICKER_DURATION);
    let mut bot = flicker(speed);
    bot.advance(frame(56) / 2.0);
    let halfway = bot.shape();
    let mut player = flicker(1.0);
    player.advance(frame(56) / 2.0);
    assert_ne!(halfway, player.shape());
}

#[test]
fn test_geometry_proxies_the_tank() {
    let flicker = flicker(1.0);
    assert_eq!(flicker.x(), 32.0);
    assert_eq!(flicker.y(), 48.0);
    assert_eq!(flicker.rect(), Rect::new(32.0, 48.0, 16.0, 16.0));
    assert_eq!(flicker.tank.color, TankColor::Silver);
}

#[test]
fn test_shape_index_matches_variant() {
    assert_eq!(FlickerShape::Zero.index(), 0);
    assert_eq!(FlickerShape::One.index(), 1);
    assert_eq!(FlickerShape::Two.index(), 2);
    assert_eq!(FlickerShape::Three.index(), 3);
}
