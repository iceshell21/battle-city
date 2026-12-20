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
fn test_draws_bullet() {
    let mut canvas = PixelCanvas::new(3, 3);
    draw_bullet(&mut canvas);
    assert!(canvas
        .pixels()
        .chunks(4)
        .all(|pixel| pixel == [0xad, 0xad, 0xad, 0xff]));
}

#[test]
fn test_draws_helmet_in_four_corners() {
    let mut canvas = PixelCanvas::new(16, 16);
    draw_helmet(&mut canvas, 0);
    assert!(painted(&canvas) > 0);
    for (min_x, min_y) in [(0, 0), (8, 0), (0, 8), (8, 8)] {
        let count = (min_x..min_x + 8)
            .flat_map(|x| (min_y..min_y + 8).map(move |y| (x, y)))
            .filter(|&(x, y)| pixel_at(&canvas, x, y)[3] != 0)
            .count();
        assert!(count > 0, "quadrant {min_x},{min_y}");
    }
    let mut second = PixelCanvas::new(16, 16);
    draw_helmet(&mut second, 1);
    assert!(painted(&second) > 0);
}

fn assert_palette(canvas: &PixelCanvas, palette: &[[u8; 4]]) {
    for pixel in canvas.pixels().chunks(4) {
        if pixel[3] == 0 {
            continue;
        }
        let value = [pixel[0], pixel[1], pixel[2], pixel[3]];
        assert!(palette.contains(&value), "unexpected color {value:?}");
    }
}

const EXPLOSION_PALETTE: [[u8; 4]; 3] = [
    [0xff, 0xff, 0xfe, 0xff],
    [0x59, 0x0d, 0x79, 0xff],
    [0xb5, 0x31, 0x21, 0xff],
];

const POWER_UP_PALETTE: [[u8; 4]; 3] = [
    [0xff, 0xff, 0xff, 0xff],
    [0xad, 0xad, 0xad, 0xff],
    [0x00, 0x42, 0x4a, 0xff],
];

#[test]
fn test_draws_every_explosion_frame() {
    for shape in ["s0", "s1", "s2"] {
        let mut canvas = PixelCanvas::new(16, 16);
        draw_explosion(&mut canvas, shape);
        assert!(painted(&canvas) > 0, "{shape}");
        assert_palette(&canvas, &EXPLOSION_PALETTE);
    }
    for shape in ["b0", "b1"] {
        let mut canvas = PixelCanvas::new(32, 32);
        draw_explosion(&mut canvas, shape);
        assert!(painted(&canvas) > 0, "{shape}");
        assert_palette(&canvas, &EXPLOSION_PALETTE);
    }
}

#[test]
fn test_big_explosion_covers_all_quadrants() {
    for shape in ["b0", "b1"] {
        let mut canvas = PixelCanvas::new(32, 32);
        draw_explosion(&mut canvas, shape);
        for (min_x, min_y) in [(0, 0), (16, 0), (0, 16), (16, 16)] {
            let count = (min_x..min_x + 16)
                .flat_map(|x| (min_y..min_y + 16).map(move |y| (x, y)))
                .filter(|&(x, y)| pixel_at(&canvas, x, y)[3] != 0)
                .count();
            assert!(count > 0, "{shape} quadrant {min_x},{min_y}");
        }
    }
}

#[test]
fn test_explosion_grids_fit_their_canvases() {
    for (grid, width, height) in [
        (EXPLOSION_S0, 16u32, 16u32),
        (EXPLOSION_S1, 16, 16),
        (EXPLOSION_S2, 16, 16),
        (EXPLOSION_B0, 32, 32),
        (EXPLOSION_B1, 32, 32),
    ] {
        assert!(grid.len() <= height as usize);
        for row in grid {
            assert!(row.chars().count() <= width as usize, "{row:?}");
        }
    }
}

#[test]
fn test_draws_every_power_up_icon() {
    for name in ["tank", "star", "grenade", "timer", "helmet", "shovel"] {
        let mut canvas = PixelCanvas::new(16, 16);
        draw_power_up(&mut canvas, name);
        assert!(painted(&canvas) > 0, "{name}");
        assert_palette(&canvas, &POWER_UP_PALETTE);
        assert_eq!(pixel_at(&canvas, 1, 0), [0xff, 0xff, 0xff, 0xff], "{name}");
        assert_eq!(pixel_at(&canvas, 14, 0), [0xad, 0xad, 0xad, 0xff], "{name}");
        for x in 0..16 {
            assert_eq!(pixel_at(&canvas, x, 15), [0, 0, 0, 0], "{name}");
        }
    }
}

#[test]
fn test_draws_score_popup_glyphs() {
    let mut canvas = PixelCanvas::new(16, 16);
    draw_score(&mut canvas, 100);
    assert_eq!(pixel_at(&canvas, 3, 4), [0xff, 0xff, 0xff, 0xff]);
    assert_eq!(pixel_at(&canvas, 7, 4), [0xff, 0xff, 0xff, 0xff]);
    assert_eq!(pixel_at(&canvas, 6, 5), [0xff, 0xff, 0xff, 0xff]);
    assert_eq!(pixel_at(&canvas, 12, 4), [0xff, 0xff, 0xff, 0xff]);
    assert_eq!(pixel_at(&canvas, 0, 0), [0, 0, 0, 0]);
}

#[test]
fn test_score_glyphs_stay_in_row_band() {
    for score in [100, 200, 300, 400, 500] {
        let mut canvas = PixelCanvas::new(16, 16);
        draw_score(&mut canvas, score);
        for y in 0..16u32 {
            for x in 0..16u32 {
                if !(4..=10).contains(&y) {
                    assert_eq!(pixel_at(&canvas, x, y)[3], 0, "score {score} at {x},{y}");
                }
            }
        }
    }
}

#[test]
fn test_score_popups_are_distinct() {
    let mut canvases = Vec::new();
    for score in [100, 200, 300, 400, 500] {
        let mut canvas = PixelCanvas::new(16, 16);
        draw_score(&mut canvas, score);
        canvases.push(canvas);
    }
    for (index, first) in canvases.iter().enumerate() {
        for second in canvases.iter().skip(index + 1) {
            assert_ne!(first, second);
        }
    }
}

#[test]
fn test_score_zeros_match_across_scores() {
    let mut first = PixelCanvas::new(16, 16);
    draw_score(&mut first, 100);
    for score in [200, 300, 400, 500] {
        let mut canvas = PixelCanvas::new(16, 16);
        draw_score(&mut canvas, score);
        for y in 0..16u32 {
            for x in 6..16u32 {
                assert_eq!(pixel_at(&canvas, x, y), pixel_at(&first, x, y), "{score}");
            }
        }
    }
}

#[test]
fn test_ignores_unknown_effect_shapes() {
    let mut canvas = PixelCanvas::new(32, 32);
    draw_explosion(&mut canvas, "x");
    draw_power_up(&mut canvas, "x");
    draw_score(&mut canvas, 150);
    assert_eq!(painted(&canvas), 0);
}

#[test]
fn test_draws_flicker_shapes() {
    let mut smallest = PixelCanvas::new(16, 16);
    draw_flicker(&mut smallest, 0);
    assert_eq!(pixel_at(&smallest, 7, 3), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&smallest, 3, 7), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&smallest, 0, 7), [0, 0, 0, 0]);

    let mut largest = PixelCanvas::new(16, 16);
    draw_flicker(&mut largest, 3);
    assert_eq!(pixel_at(&largest, 0, 7), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&largest, 7, 0), [255, 255, 255, 255]);
    assert!(painted(&largest) > painted(&smallest));
}
