use super::*;

fn pixel_at(canvas: &PixelCanvas, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * canvas.width() + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&canvas.pixels()[index..index + 4]);
    pixel
}

#[test]
fn test_rect_fills_and_clips() {
    let mut canvas = PixelCanvas::new(4, 4);
    canvas.rect(1, 1, 2, 2, Color::WHITE);
    assert_eq!(canvas.height(), 4);
    assert_eq!(pixel_at(&canvas, 1, 1), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 2, 2), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 0, 0), [0, 0, 0, 0]);
    let mut clipped = PixelCanvas::new(2, 2);
    clipped.rect(1, 1, 5, 5, Color::WHITE);
    assert_eq!(pixel_at(&clipped, 1, 1), [255, 255, 255, 255]);
}

#[test]
fn test_pixel_paints_one_cell() {
    let mut canvas = PixelCanvas::new(3, 3);
    canvas.pixel(1, 2, Color::BLACK);
    assert_eq!(pixel_at(&canvas, 1, 2), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 0, 2), [0, 0, 0, 0]);
    canvas.pixel(-1, 0, Color::WHITE);
    canvas.pixel(3, 0, Color::WHITE);
}

#[test]
fn test_bitmap_stamps_scheme() {
    let scheme = ColorScheme::from([('W', Color::WHITE), ('R', Color::srgb(1.0, 0.0, 0.0))]);
    let mut canvas = PixelCanvas::new(4, 2);
    canvas.bitmap(&["WR", ".W"], &scheme, 1, 0);
    assert_eq!(pixel_at(&canvas, 1, 0), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 2, 1), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 0, 0), [0, 0, 0, 0]);
    assert_eq!(pixel_at(&canvas, 1, 1), [0, 0, 0, 0]);
}

#[test]
fn test_path_fills_polygon() {
    let mut canvas = PixelCanvas::new(4, 4);
    canvas.path("M0 0 L4 0 L4 4 L0 4 Z", Color::WHITE);
    for y in 0..4 {
        for x in 0..4 {
            assert_eq!(pixel_at(&canvas, x, y), [255, 255, 255, 255]);
        }
    }
}

#[test]
fn test_path_supports_relative_segments() {
    let mut canvas = PixelCanvas::new(4, 4);
    canvas.path("M0 0 h4 v4 h-4 z", Color::WHITE);
    assert_eq!(pixel_at(&canvas, 0, 0), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 3, 3), [255, 255, 255, 255]);
}

#[test]
fn test_bitmap_skips_missing_chars_case_sensitively() {
    let scheme = ColorScheme::from([('a', Color::WHITE)]);
    let mut canvas = PixelCanvas::new(2, 1);
    canvas.bitmap(&["aA"], &scheme, 0, 0);
    assert_eq!(pixel_at(&canvas, 0, 0), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 1, 0), [0, 0, 0, 0]);
}

#[test]
fn test_blit_with_opacity_scales_alpha() {
    let mut source = PixelCanvas::new(1, 1);
    source.rect(0, 0, 1, 1, Color::WHITE);
    let mut canvas = PixelCanvas::new(1, 1);
    canvas.blit_with_opacity(&source, 0, 0, 0.5);
    assert_eq!(pixel_at(&canvas, 0, 0), [255, 255, 255, 128]);
    let mut transparent = PixelCanvas::new(1, 1);
    transparent.blit_with_opacity(&source, 0, 0, 0.0);
    assert_eq!(pixel_at(&transparent, 0, 0), [0, 0, 0, 0]);
}

#[test]
fn test_blit_resampled_nearest() {
    let mut source = PixelCanvas::new(2, 2);
    source.rect(0, 0, 1, 1, Color::WHITE);
    let mut doubled = PixelCanvas::new(4, 4);
    doubled.blit_resampled(&source, 0, 0, 2.0);
    assert_eq!(pixel_at(&doubled, 0, 0), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&doubled, 1, 1), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&doubled, 2, 0), [0, 0, 0, 0]);

    let mut halved = PixelCanvas::new(2, 2);
    halved.blit_resampled(&doubled, 0, 0, 0.5);
    assert_eq!(pixel_at(&halved, 0, 0), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&halved, 1, 0), [0, 0, 0, 0]);

    let mut ignored = PixelCanvas::new(2, 2);
    ignored.blit_resampled(&source, 0, 0, 0.0);
    assert_eq!(pixel_at(&ignored, 0, 0), [0, 0, 0, 0]);
}

#[test]
fn test_path_parses_numbers_and_commands() {
    let commands = path_commands("M1.5 -2 L3,4h5");
    assert_eq!(commands.len(), 3);
    assert_eq!(commands[0].letter, 'M');
    assert_eq!(commands[0].values, vec![1.5, -2.0]);
    assert_eq!(commands[1].values, vec![3.0, 4.0]);
    assert_eq!(commands[2].values, vec![5.0]);
}
