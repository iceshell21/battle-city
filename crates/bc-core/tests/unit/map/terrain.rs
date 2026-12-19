use super::*;

#[test]
fn test_collides_with_brick_subcell() {
    let mut map = TerrainMap::new();
    map.set_brick(0, 0, true);
    assert!(map.collide_brick(Rect::new(0.0, 0.0, 16.0, 16.0), 0.0));
    assert!(!map.collide_brick(Rect::new(4.0, 0.0, 16.0, 16.0), -0.01));
}

#[test]
fn test_collects_boundary_inclusive_indices() {
    let mut map = TerrainMap::new();
    map.set_brick(0, 1, true);
    let indices = map.brick_indices_in(Rect::new(0.0, 0.0, 4.0, 4.0));
    assert_eq!(indices, vec![1]);
    let touching = map.brick_indices_in(Rect::new(0.5, 0.0, 3.5, 4.0));
    assert_eq!(touching, vec![1]);
}

#[test]
fn test_removes_bricks_and_bumps_version_once() {
    let mut map = TerrainMap::new();
    map.set_brick(0, 0, true);
    map.set_brick(0, 1, true);
    map.remove_bricks(&[0, 1, 1]);
    assert_eq!(map.version(), 1);
    assert!(!map.brick_at(0, 0));
    map.remove_bricks(&[0]);
    assert_eq!(map.version(), 1);
}

#[test]
fn test_looks_up_snow_by_pixel() {
    let mut map = TerrainMap::new();
    map.set_snow(1, 2, true);
    assert!(map.is_snow_at(32.0, 16.0));
    assert!(!map.is_snow_at(16.0, 16.0));
    assert!(!map.is_snow_at(-1.0, 16.0));
    assert!(!map.is_snow_at(32.0, 208.0));
}

#[test]
fn test_shovel_converts_eagle_walls() {
    let mut map = TerrainMap::new();
    map.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    map.shovel_convert(ShovelTarget::Steel, &[]);
    assert!(map.steel_at(24, 12));
    assert_eq!(map.version(), 1);
    map.shovel_convert(ShovelTarget::Brick, &[]);
    assert!(!map.steel_at(24, 12));
    assert!(map.brick_at(48, 24));
    assert_eq!(map.version(), 2);
}

#[test]
fn test_shovel_skips_excluded_cells() {
    let mut map = TerrainMap::new();
    map.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    let exclude = Rect::new(88.0, 184.0, 31.0, 31.0);
    map.shovel_convert(ShovelTarget::Steel, &[exclude]);
    assert!(!map.steel_at(24, 12));
}

#[test]
fn test_eagle_bounds_tank() {
    let mut map = TerrainMap::new();
    map.set_eagle(Some(Point { x: 64.0, y: 64.0 }));
    assert_eq!(map.eagle_rect(), Some(Rect::new(64.0, 64.0, 16.0, 16.0)));
    map.destroy_eagle();
    assert!(map.eagle_broken());
    assert_eq!(map.eagle_rect(), Some(Rect::new(64.0, 64.0, 16.0, 16.0)));
}
