use super::*;

const ALL_COLORS: [TankColor; 4] = [
    TankColor::Yellow,
    TankColor::Green,
    TankColor::Silver,
    TankColor::Red,
];

const ALL_LEVELS: [TankLevel; 4] = [
    TankLevel::Basic,
    TankLevel::Fast,
    TankLevel::Power,
    TankLevel::Armor,
];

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

fn palette(color: TankColor) -> Vec<[u8; 4]> {
    let scheme = tank_scheme(color);
    [scheme.a, scheme.b, scheme.c]
        .iter()
        .map(|color| color.to_srgba().to_u8_array())
        .collect()
}

#[test]
fn test_palette_matches_engine_constants() {
    assert_eq!(
        tank_scheme(TankColor::Yellow),
        TankScheme {
            a: Color::srgb_u8(0xe7, 0xe7, 0x94),
            b: Color::srgb_u8(0xe7, 0x9c, 0x21),
            c: Color::srgb_u8(0x6b, 0x6b, 0x00),
        }
    );
    assert_eq!(
        tank_scheme(TankColor::Green),
        TankScheme {
            a: Color::srgb_u8(0xb5, 0xf7, 0xce),
            b: Color::srgb_u8(0x00, 0x8c, 0x31),
            c: Color::srgb_u8(0x00, 0x52, 0x00),
        }
    );
    assert_eq!(
        tank_scheme(TankColor::Silver),
        TankScheme {
            a: Color::srgb_u8(0xff, 0xff, 0xff),
            b: Color::srgb_u8(0xad, 0xad, 0xad),
            c: Color::srgb_u8(0x00, 0x42, 0x4a),
        }
    );
    assert_eq!(
        tank_scheme(TankColor::Red),
        TankScheme {
            a: Color::srgb_u8(0xff, 0xff, 0xff),
            b: Color::srgb_u8(0xb5, 0x31, 0x21),
            c: Color::srgb_u8(0x5a, 0x00, 0x7b),
        }
    );
}

#[test]
fn test_draws_every_tank_combination() {
    for side in [TankSide::Player, TankSide::Bot] {
        for level in ALL_LEVELS {
            for color in ALL_COLORS {
                for shape in 0..2 {
                    let mut canvas = PixelCanvas::new(16, 16);
                    draw_tank(&mut canvas, side, level, color, shape);
                    assert!(painted(&canvas) > 0, "{side:?} {level:?} {color:?} {shape}");
                    let colors = palette(color);
                    for pixel in canvas.pixels().chunks(4) {
                        if pixel[3] == 0 {
                            continue;
                        }
                        let value = [pixel[0], pixel[1], pixel[2], pixel[3]];
                        assert!(colors.contains(&value), "unexpected color {value:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn test_tread_shapes_differ() {
    for side in [TankSide::Player, TankSide::Bot] {
        for level in ALL_LEVELS {
            for color in ALL_COLORS {
                let mut first = PixelCanvas::new(16, 16);
                draw_tank(&mut first, side, level, color, 0);
                let mut second = PixelCanvas::new(16, 16);
                draw_tank(&mut second, side, level, color, 1);
                assert_ne!(first, second, "{side:?} {level:?} {color:?}");
            }
        }
    }
}

#[test]
fn test_stamps_bitmap_rows_in_order() {
    let mut canvas = PixelCanvas::new(16, 16);
    draw_tank(
        &mut canvas,
        TankSide::Player,
        TankLevel::Basic,
        TankColor::Silver,
        0,
    );
    let scheme = tank_scheme(TankColor::Silver);
    assert_eq!(pixel_at(&canvas, 1, 4), scheme.a.to_srgba().to_u8_array());
    assert_eq!(pixel_at(&canvas, 2, 4), scheme.b.to_srgba().to_u8_array());
    assert_eq!(pixel_at(&canvas, 3, 4), scheme.b.to_srgba().to_u8_array());
}

#[test]
fn test_parses_tank_keys() {
    let mut canvas = PixelCanvas::new(16, 16);
    draw_tank_key(&mut canvas, "player/power/red/1");
    let mut expected = PixelCanvas::new(16, 16);
    draw_tank(
        &mut expected,
        TankSide::Player,
        TankLevel::Power,
        TankColor::Red,
        1,
    );
    assert_eq!(canvas, expected);

    let mut empty = PixelCanvas::new(16, 16);
    draw_tank_key(&mut empty, "player/power/red");
    draw_tank_key(&mut empty, "player/power/purple/1");
    draw_tank_key(&mut empty, "player/power/red/1/extra");
    assert_eq!(painted(&empty), 0);
}
