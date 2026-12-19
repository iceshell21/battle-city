use super::*;

fn small() -> Explosion {
    Explosion::new(1, Point { x: 10.0, y: 20.0 }, ExplosionKind::Small)
}

#[test]
fn test_selects_shape_by_elapsed_time() {
    let mut explosion = small();
    assert_eq!(explosion.shape(), ExplosionShape::Small0);
    explosion.advance(frame(4));
    assert_eq!(explosion.shape(), ExplosionShape::Small1);
    explosion.advance(frame(3));
    assert_eq!(explosion.shape(), ExplosionShape::Small2);
    explosion.advance(frame(2));
    assert_eq!(explosion.shape(), ExplosionShape::Small2);
}

#[test]
fn test_boundary_shows_next_shape() {
    let mut explosion = small();
    explosion.advance(frame(4) - 0.001);
    assert_eq!(explosion.shape(), ExplosionShape::Small0);
    explosion.advance(0.001);
    assert_eq!(explosion.shape(), ExplosionShape::Small1);
}

#[test]
fn test_marks_done_at_end_of_timeline() {
    let mut explosion = small();
    explosion.advance(frame(8));
    assert!(!explosion.done);
    explosion.advance(frame(1));
    assert!(explosion.done);
}

#[test]
fn test_big_explosion_lasts_thirty_six_frames() {
    let explosion = Explosion::new(2, Point { x: 0.0, y: 0.0 }, ExplosionKind::Big);
    assert_eq!(explosion.total_duration(), BIG_EXPLOSION_DURATION);
    assert_eq!(explosion.total_duration(), frame(36));
}

#[test]
fn test_walks_big_timeline_shapes() {
    let mut explosion = Explosion::new(3, Point { x: 0.0, y: 0.0 }, ExplosionKind::Big);
    let expected = [
        (ExplosionShape::Small0, frame(7)),
        (ExplosionShape::Small1, frame(5)),
        (ExplosionShape::Small2, frame(7)),
        (ExplosionShape::Big0, frame(5)),
        (ExplosionShape::Big1, frame(7)),
        (ExplosionShape::Small2, frame(5)),
    ];
    for (shape, duration) in expected {
        assert_eq!(explosion.shape(), shape);
        explosion.advance(duration);
    }
    assert!(explosion.done);
}
