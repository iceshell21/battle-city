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

#[test]
fn test_supports_char_matches_glyph_set() {
    for character in " 0123456789abcdefghijklmnopqrstuvwxyz-+:. /?#ⅠⅡ←↑→↓©".chars() {
        assert!(supports_char(character), "{character:?}");
    }
    assert!(supports_char('A'), "uppercase maps to the lowercase glyph");
    for character in ['я', '_', '*', '(', 'あ'] {
        assert!(!supports_char(character), "{character:?}");
    }
}

#[test]
fn test_unknown_char_is_blank_but_advances() {
    let mut canvas = PixelCanvas::new(16, 8);
    draw_text(&mut canvas, "я1", 0, 0, Color::WHITE);
    let in_cell = |canvas: &PixelCanvas, cell: u32| {
        (cell * 8..cell * 8 + 8).any(|x| (0..8).any(|y| pixel_at(canvas, x, y)[3] != 0))
    };
    assert!(!in_cell(&canvas, 0), "unsupported character is blank");
    assert!(
        in_cell(&canvas, 1),
        "the next character keeps its 8 px cell"
    );
}

#[test]
fn test_wraps_by_fixed_length() {
    assert_eq!(wrapped_lines("", 3), Vec::<String>::new());
    assert_eq!(wrapped_lines("abcdefg", 3), vec!["abc", "def", "g"]);
    assert_eq!(wrapped_lines("abcdef", 3), vec!["abc", "def"]);
    assert_eq!(wrapped_lines("abc", 0), Vec::<String>::new());
    assert_eq!(wrapped_lines("ⅠⅡ←", 2), vec!["ⅠⅡ", "←"]);
}

#[test]
fn test_draws_wrapped_lines_at_pitch() {
    let mut canvas = PixelCanvas::new(8, 24);
    draw_wrapped_text(
        &mut canvas,
        "11",
        0,
        0,
        1,
        DEFAULT_LINE_SPACING,
        Color::WHITE,
    );
    let painted_rows = |canvas: &PixelCanvas, from: u32, to: u32| {
        (from..to)
            .flat_map(|y| (0..8).map(move |x| (x, y)))
            .filter(|(x, y)| pixel_at(canvas, *x, *y)[3] != 0)
            .count()
    };
    assert!(painted_rows(&canvas, 0, 8) > 0);
    assert_eq!(painted_rows(&canvas, 8, 12), 0, "the pitch leaves a gap");
    assert!(painted_rows(&canvas, 12, 20) > 0);
}
