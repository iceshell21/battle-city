use super::*;

fn pixel_at(canvas: &PixelCanvas, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * canvas.width() + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&canvas.pixels()[index..index + 4]);
    pixel
}

fn painted(canvas: &PixelCanvas) -> usize {
    canvas
        .pixels()
        .chunks(4)
        .filter(|pixel| pixel[3] != 0)
        .count()
}

#[test]
fn test_advances_one_cell_per_character() {
    let mut canvas = PixelCanvas::new(24, 8);
    draw_text(&mut canvas, "111", 0, 0, Color::WHITE);
    for cell in 0..3u32 {
        assert_eq!(
            pixel_at(&canvas, cell * 8 + 4, 0),
            [255, 255, 255, 255],
            "cell {cell}"
        );
    }
}

#[test]
fn test_unsupported_character_is_blank() {
    let mut canvas = PixelCanvas::new(16, 8);
    draw_text(&mut canvas, "яя", 0, 0, Color::WHITE);
    assert_eq!(painted(&canvas), 0);
}

#[test]
fn test_space_is_blank() {
    let mut canvas = PixelCanvas::new(8, 8);
    draw_text(&mut canvas, " ", 0, 0, Color::WHITE);
    assert_eq!(painted(&canvas), 0);
}

#[test]
fn test_text_width_is_eight_per_character() {
    assert_eq!(text_width(""), 0);
    assert_eq!(text_width("abc"), 24);
}

#[test]
fn test_is_case_insensitive() {
    let mut upper = PixelCanvas::new(8, 8);
    draw_text(&mut upper, "A", 0, 0, Color::WHITE);
    let mut lower = PixelCanvas::new(8, 8);
    draw_text(&mut lower, "a", 0, 0, Color::WHITE);
    assert_eq!(upper, lower);
    assert!(painted(&upper) > 0);
}

#[test]
fn test_draws_every_supported_character() {
    for character in " 0123456789abcdefghijklmnopqrstuvwxyz-+:. /?#".chars() {
        let mut canvas = PixelCanvas::new(8, 8);
        draw_glyph(&mut canvas, character, 0, 0, Color::WHITE);
        if character == ' ' {
            continue;
        }
        assert!(painted(&canvas) > 0, "{character:?}");
    }
}

#[test]
fn test_draws_symbol_glyphs() {
    for character in ['Ⅰ', 'Ⅱ', '←', '↑', '→', '↓', '©'] {
        let mut canvas = PixelCanvas::new(8, 8);
        draw_glyph(&mut canvas, character, 0, 0, Color::WHITE);
        assert!(painted(&canvas) > 0, "{character:?}");
    }
}

#[test]
fn test_half_scale_downsamples() {
    let mut full = PixelCanvas::new(8, 8);
    draw_text(&mut full, "l", 0, 0, Color::WHITE);
    let mut half = PixelCanvas::new(4, 4);
    draw_text_half(&mut half, "l", 0, 0, Color::WHITE);
    assert!(painted(&half) > 0);
    assert!(painted(&half) < painted(&full));
}

#[test]
fn test_colors_the_glyph() {
    let mut canvas = PixelCanvas::new(8, 8);
    draw_text(&mut canvas, "l", 0, 0, Color::srgb(1.0, 0.0, 0.0));
    assert_eq!(pixel_at(&canvas, 2, 0), [255, 0, 0, 255]);
}
