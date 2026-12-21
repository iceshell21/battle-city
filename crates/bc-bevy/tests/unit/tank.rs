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
fn test_key_names_color_and_shape() {
    let tank = Tank::new(1, TankSide::Bot, 0.0, 0.0);
    assert_eq!(tank_key(&tank, 0.0, 0), "tank/bot/basic/silver/0");
    assert_eq!(tank_key(&tank, 0.0, 1), "tank/bot/basic/silver/1");
    let player = Tank::new(2, TankSide::Player, 0.0, 0.0);
    assert_eq!(tank_key(&player, 0.0, 0), "tank/player/basic/yellow/0");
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

#[test]
fn test_player_color_is_fixed() {
    let mut tank = Tank::new(1, TankSide::Player, 0.0, 0.0);
    tank.color = TankColor::Green;
    assert_eq!(tank_color(&tank, 12_345.0), TankColor::Green);
}

#[test]
fn test_power_up_carrier_alternates() {
    let mut tank = Tank::new(1, TankSide::Bot, 0.0, 0.0);
    tank.with_power_up = true;
    tank.born_at = 100.0;
    assert_eq!(tank_color(&tank, 100.0), TankColor::Red);
    assert_eq!(tank_color(&tank, 100.0 + frame(8) - 0.001), TankColor::Red);
    assert_eq!(tank_color(&tank, 100.0 + frame(8)), TankColor::Silver);
    assert_eq!(tank_color(&tank, 100.0 + frame(15)), TankColor::Silver);
    assert_eq!(tank_color(&tank, 100.0 + frame(16)), TankColor::Red);
}

#[test]
fn test_armor_flashes_by_hp() {
    let sequences: [(u32, [TankColor; 4]); 3] = [
        (
            2,
            [
                TankColor::Green,
                TankColor::Yellow,
                TankColor::Green,
                TankColor::Yellow,
            ],
        ),
        (
            3,
            [
                TankColor::Silver,
                TankColor::Yellow,
                TankColor::Silver,
                TankColor::Yellow,
            ],
        ),
        (
            4,
            [
                TankColor::Silver,
                TankColor::Green,
                TankColor::Silver,
                TankColor::Green,
            ],
        ),
    ];
    for (hp, sequence) in sequences {
        let mut tank = Tank::new(1, TankSide::Bot, 0.0, 0.0);
        tank.level = TankLevel::Armor;
        tank.hp = hp;
        for (index, color) in sequence.iter().enumerate() {
            let start = match index {
                0 => 0.0,
                1 => frame(3),
                2 => frame(4),
                _ => frame(5),
            };
            assert_eq!(tank_color(&tank, start), *color, "hp {hp} segment {index}");
        }
        assert_eq!(
            tank_color(&tank, frame(6) + 1.0),
            sequence[0],
            "hp {hp} wraps"
        );
    }
}

#[test]
fn test_armor_with_other_hp_keeps_base_color() {
    let mut tank = Tank::new(1, TankSide::Bot, 0.0, 0.0);
    tank.level = TankLevel::Armor;
    tank.hp = 1;
    assert_eq!(tank_color(&tank, frame(2)), TankColor::Silver);

    let mut basic = Tank::new(2, TankSide::Bot, 0.0, 0.0);
    basic.hp = 4;
    assert_eq!(tank_color(&basic, frame(2)), TankColor::Silver);
}

#[test]
fn test_negative_elapsed_uses_first_entry() {
    let mut tank = Tank::new(1, TankSide::Bot, 0.0, 0.0);
    tank.with_power_up = true;
    tank.born_at = 500.0;
    assert_eq!(tank_color(&tank, 400.0), TankColor::Red);
}

#[test]
fn test_icon_direction_transform() {
    assert_eq!(direction_point(Direction::Up, 10, 20, 0, 0), (10, 20));
    assert_eq!(direction_point(Direction::Up, 10, 20, 15, 15), (25, 35));
    assert_eq!(direction_point(Direction::Down, 10, 20, 0, 0), (25, 36));
    assert_eq!(direction_point(Direction::Down, 10, 20, 15, 15), (10, 21));
    assert_eq!(direction_point(Direction::Left, 10, 20, 0, 0), (10, 35));
    assert_eq!(direction_point(Direction::Left, 10, 20, 15, 15), (25, 20));
    assert_eq!(direction_point(Direction::Right, 10, 20, 0, 0), (26, 20));
    assert_eq!(direction_point(Direction::Right, 10, 20, 15, 15), (11, 35));
}

#[test]
fn test_tank_icon_rotates_the_same_pixels() {
    let count = |canvas: &PixelCanvas| {
        canvas
            .pixels()
            .chunks(4)
            .filter(|pixel| pixel[3] != 0)
            .count()
    };
    let icon = TankIcon {
        side: TankSide::Player,
        level: TankLevel::Basic,
        color: TankColor::Yellow,
        direction: Direction::Up,
        shape: 0,
    };
    let mut up = PixelCanvas::new(40, 40);
    icon.draw(&mut up, 8, 8);
    let mut down = PixelCanvas::new(40, 40);
    TankIcon {
        direction: Direction::Down,
        ..icon
    }
    .draw(&mut down, 8, 8);
    assert!(count(&up) > 0);
    assert_eq!(count(&up), count(&down));
    assert_ne!(up, down);
}
