use super::*;
use bevy::color::ColorToPacked;

fn pixel_at(canvas: &PixelCanvas, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * canvas.width() + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&canvas.pixels()[index..index + 4]);
    pixel
}

fn rgba(color: Color) -> [u8; 4] {
    color.to_srgba().to_u8_array()
}

fn count(canvas: &PixelCanvas, color: Color) -> usize {
    let expected = rgba(color);
    (0..canvas.height())
        .flat_map(|y| (0..canvas.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| pixel_at(canvas, x, y) == expected)
        .count()
}

#[test]
fn test_brick_shape_alternates() {
    assert!(brick_shape(0, 0));
    assert!(!brick_shape(0, 1));
    assert!(!brick_shape(1, 0));
    assert!(brick_shape(1, 1));
}

#[test]
fn test_brick_shape_key() {
    assert_eq!(brick_shape_key(0, 0), "brick/true");
    assert_eq!(brick_shape_key(0, 1), "brick/false");
    assert_eq!(brick_shape_key(2, 2), "brick/true");
}

#[test]
fn test_draws_brick_shapes() {
    let mut first = PixelCanvas::new(4, 4);
    draw_brick(&mut first, true);
    assert_eq!(pixel_at(&first, 0, 0), rgba(BRICK_RED));
    assert_eq!(pixel_at(&first, 0, 1), rgba(BRICK_ORANGE));
    assert_eq!(pixel_at(&first, 0, 3), rgba(BRICK_BASE));
    assert_eq!(pixel_at(&first, 3, 0), rgba(BRICK_RED));

    let mut second = PixelCanvas::new(4, 4);
    draw_brick(&mut second, false);
    assert_eq!(pixel_at(&second, 0, 0), rgba(BRICK_BASE));
    assert_eq!(pixel_at(&second, 1, 0), rgba(BRICK_RED));
    assert_eq!(pixel_at(&second, 2, 1), rgba(BRICK_ORANGE));
    assert_eq!(pixel_at(&second, 1, 3), rgba(BRICK_BASE));
}

#[test]
fn test_draws_steel() {
    let mut canvas = PixelCanvas::new(8, 8);
    draw_steel(&mut canvas);
    assert_eq!(pixel_at(&canvas, 0, 0), rgba(STEEL_LIGHT));
    assert_eq!(pixel_at(&canvas, 2, 2), rgba(WHITE));
    assert_eq!(pixel_at(&canvas, 4, 4), rgba(WHITE));
    assert_eq!(pixel_at(&canvas, 7, 7), rgba(GRAY_DARK));
}

#[test]
fn test_draws_river_frames() {
    let mut first = PixelCanvas::new(16, 16);
    draw_river(&mut first, 0);
    let mut second = PixelCanvas::new(16, 16);
    draw_river(&mut second, 1);
    assert_eq!(count(&first, RIVER_HIGHLIGHT), 9 * 4);
    assert_eq!(count(&second, RIVER_HIGHLIGHT), 10 * 4);
    assert_eq!(pixel_at(&first, 0, 0), rgba(RIVER_BLUE));
    assert_eq!(pixel_at(&first, 5, 0), rgba(RIVER_HIGHLIGHT));
    assert_eq!(pixel_at(&first, 13, 0), rgba(RIVER_HIGHLIGHT));
    assert_eq!(pixel_at(&first, 5, 8), rgba(RIVER_HIGHLIGHT));
    assert_eq!(pixel_at(&second, 7, 0), rgba(RIVER_HIGHLIGHT));
}

#[test]
fn test_draws_forest() {
    let mut canvas = PixelCanvas::new(16, 16);
    draw_forest(&mut canvas);
    assert_eq!(pixel_at(&canvas, 0, 0), [0, 0, 0, 0]);
    assert_eq!(pixel_at(&canvas, 1, 0), rgba(FOREST_DARK));
    assert_eq!(pixel_at(&canvas, 4, 0), rgba(FOREST_MID));
    assert_eq!(pixel_at(&canvas, 6, 0), rgba(FOREST_LIGHT));
    assert_eq!(pixel_at(&canvas, 8, 8), [0, 0, 0, 0]);
    assert_eq!(pixel_at(&canvas, 9, 8), rgba(FOREST_DARK));
}

#[test]
fn test_draws_snow() {
    let mut canvas = PixelCanvas::new(16, 16);
    draw_snow(&mut canvas);
    assert_eq!(pixel_at(&canvas, 0, 0), rgba(SNOW_SHADOW));
    assert_eq!(pixel_at(&canvas, 3, 0), rgba(SNOW_WHITE));
    assert_eq!(pixel_at(&canvas, 4, 0), rgba(SNOW_SHADOW));
    assert_eq!(pixel_at(&canvas, 0, 3), rgba(SNOW_WHITE));
    assert_eq!(pixel_at(&canvas, 0, 4), rgba(SNOW_SHADOW));
    assert_eq!(pixel_at(&canvas, 7, 7), rgba(SNOW_GRAY));
    assert_eq!(pixel_at(&canvas, 8, 0), rgba(SNOW_SHADOW));
}

#[test]
fn test_draws_eagle_initial() {
    let mut canvas = PixelCanvas::new(16, 16);
    draw_eagle_initial(&mut canvas);
    assert_eq!(count(&canvas, EAGLE_RED), 7);
    assert_eq!(pixel_at(&canvas, 8, 3), rgba(EAGLE_RED));
    assert!(count(&canvas, GRAY_DARK) > 50);
}

#[test]
fn test_draws_eagle_broken() {
    let mut canvas = PixelCanvas::new(16, 16);
    draw_eagle_broken(&mut canvas);
    assert_eq!(count(&canvas, EAGLE_RED), 0);
    assert!(count(&canvas, EAGLE_ORANGE) > 0);
    assert!(count(&canvas, GRAY_DARK) > 0);
    assert_eq!(pixel_at(&canvas, 0, 0), [0, 0, 0, 0]);
}
