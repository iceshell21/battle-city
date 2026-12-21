//! Tank sprite art and time-dependent tank colors.
//!
//! Every tank is 16x16 and drawn facing up; the renderer rotates the sprite for
//! the other directions. Shape 0/1 is the two-frame tread animation. Colors
//! come from a three-role palette per tank color, and bots may override the
//! palette color over time (power-up carriers alternate, armor flashes by hp).

use bc_core::constants::frame;
use bc_core::entities::Tank;
use bc_core::types::{Direction, TankColor, TankLevel, TankSide};
use bevy::prelude::*;

use super::draw::{ColorScheme, PixelCanvas};

/// One tank palette: `a` light, `b` mid, `c` dark.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TankScheme {
    /// Light role.
    pub a: Color,
    /// Mid role.
    pub b: Color,
    /// Dark role.
    pub c: Color,
}

impl TankScheme {
    /// Character scheme used by the bitmap primitive.
    fn pixels(&self) -> ColorScheme {
        let mut scheme = ColorScheme::new();
        scheme.insert('a', self.a);
        scheme.insert('b', self.b);
        scheme.insert('c', self.c);
        scheme
    }
}

/// Palette of a tank color.
pub fn tank_scheme(color: TankColor) -> TankScheme {
    match color {
        TankColor::Yellow => TankScheme {
            a: Color::srgb_u8(0xe7, 0xe7, 0x94),
            b: Color::srgb_u8(0xe7, 0x9c, 0x21),
            c: Color::srgb_u8(0x6b, 0x6b, 0x00),
        },
        TankColor::Green => TankScheme {
            a: Color::srgb_u8(0xb5, 0xf7, 0xce),
            b: Color::srgb_u8(0x00, 0x8c, 0x31),
            c: Color::srgb_u8(0x00, 0x52, 0x00),
        },
        TankColor::Silver => TankScheme {
            a: Color::srgb_u8(0xff, 0xff, 0xff),
            b: Color::srgb_u8(0xad, 0xad, 0xad),
            c: Color::srgb_u8(0x00, 0x42, 0x4a),
        },
        TankColor::Red => TankScheme {
            a: Color::srgb_u8(0xff, 0xff, 0xff),
            b: Color::srgb_u8(0xb5, 0x31, 0x21),
            c: Color::srgb_u8(0x5a, 0x00, 0x7b),
        },
    }
}

/// Draws one 16x16 tank facing up. `shape` selects the tread frame.
pub fn draw_tank(
    canvas: &mut PixelCanvas,
    side: TankSide,
    level: TankLevel,
    color: TankColor,
    shape: u32,
) {
    let scheme = tank_scheme(color);
    let first = shape == 0;
    match (side, level) {
        (TankSide::Player, TankLevel::Basic) => draw_player_basic(canvas, &scheme, first),
        (TankSide::Player, TankLevel::Fast) => draw_player_fast(canvas, &scheme, first),
        (TankSide::Player, TankLevel::Power) => draw_player_power(canvas, &scheme, first),
        (TankSide::Player, TankLevel::Armor) => draw_player_armor(canvas, &scheme, first),
        (TankSide::Bot, TankLevel::Basic) => draw_bot_basic(canvas, &scheme, first),
        (TankSide::Bot, TankLevel::Fast) => draw_bot_fast(canvas, &scheme, first),
        (TankSide::Bot, TankLevel::Power) => draw_bot_power(canvas, &scheme, first),
        (TankSide::Bot, TankLevel::Armor) => draw_bot_armor(canvas, &scheme, first),
    }
}

/// Destination of one source pixel of the tank icon under its direction
/// transform.
///
/// The sprite is authored facing up and the SVG transform rotates it about
/// the translated origin, which gives the asymmetric 15/16 offsets.
pub fn direction_point(direction: Direction, x: i32, y: i32, px: i32, py: i32) -> (i32, i32) {
    match direction {
        Direction::Up => (x + px, y + py),
        Direction::Down => (x + 15 - px, y + 16 - py),
        Direction::Left => (x + py, y + 15 - px),
        Direction::Right => (x + 16 - py, y + px),
    }
}

/// One static 16x16 tank icon to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TankIcon {
    /// Which side the tank fights for.
    pub side: TankSide,
    /// Strength class.
    pub level: TankLevel,
    /// Palette.
    pub color: TankColor,
    /// Facing.
    pub direction: Direction,
    /// Tread frame, 0 or 1.
    pub shape: u32,
}

impl TankIcon {
    /// Draws the icon at a position.
    ///
    /// The frame is painted facing up first and then placed pixel by pixel
    /// with the direction transform.
    pub fn draw(&self, canvas: &mut PixelCanvas, x: i32, y: i32) {
        let mut sprite = PixelCanvas::new(16, 16);
        draw_tank(&mut sprite, self.side, self.level, self.color, self.shape);
        for py in 0..16 {
            for px in 0..16 {
                let pixel = sprite.pixel_at(px, py);
                if pixel[3] == 0 {
                    continue;
                }
                let (dx, dy) = direction_point(self.direction, x, y, px as i32, py as i32);
                canvas.pixel(
                    dx,
                    dy,
                    Color::srgba_u8(pixel[0], pixel[1], pixel[2], pixel[3]),
                );
            }
        }
        bevy::log::debug!(direction = ?self.direction, shape = self.shape, "tank icon drawn");
    }
}

/// Draws a `tank/<side>/<level>/<color>/<shape>` key body.
pub fn draw_tank_key(canvas: &mut PixelCanvas, key: &str) {
    let mut parts = key.split('/');
    let (Some(side), Some(level), Some(color), Some(shape), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return;
    };
    let (Some(side), Some(level), Some(color), Ok(shape)) = (
        parse_side(side),
        parse_level(level),
        parse_color(color),
        shape.parse::<u32>(),
    ) else {
        return;
    };
    draw_tank(canvas, side, level, color, shape);
}

/// Atlas key of a tank at a time.
pub fn tank_key(tank: &Tank, time: f64, shape: u32) -> String {
    format!(
        "tank/{}/{}/{}/{shape}",
        side_name(tank.side),
        level_name(tank.level),
        color_name(tank_color(tank, time))
    )
}

/// Name of a tank side in atlas keys.
fn side_name(side: TankSide) -> &'static str {
    match side {
        TankSide::Player => "player",
        TankSide::Bot => "bot",
    }
}

/// Name of a tank level in atlas keys.
fn level_name(level: TankLevel) -> &'static str {
    match level {
        TankLevel::Basic => "basic",
        TankLevel::Fast => "fast",
        TankLevel::Power => "power",
        TankLevel::Armor => "armor",
    }
}

/// Name of a tank color in atlas keys.
fn color_name(color: TankColor) -> &'static str {
    match color {
        TankColor::Yellow => "yellow",
        TankColor::Green => "green",
        TankColor::Silver => "silver",
        TankColor::Red => "red",
    }
}

/// Parses a tank side name.
fn parse_side(name: &str) -> Option<TankSide> {
    match name {
        "player" => Some(TankSide::Player),
        "bot" => Some(TankSide::Bot),
        _ => None,
    }
}

/// Parses a tank level name.
fn parse_level(name: &str) -> Option<TankLevel> {
    match name {
        "basic" => Some(TankLevel::Basic),
        "fast" => Some(TankLevel::Fast),
        "power" => Some(TankLevel::Power),
        "armor" => Some(TankLevel::Armor),
        _ => None,
    }
}

/// Parses a tank color name.
fn parse_color(name: &str) -> Option<TankColor> {
    match name {
        "yellow" => Some(TankColor::Yellow),
        "green" => Some(TankColor::Green),
        "silver" => Some(TankColor::Silver),
        "red" => Some(TankColor::Red),
        _ => None,
    }
}

/// One entry of a color timing sequence: color and duration in frames.
type ColorTiming = &'static [(TankColor, u32)];

/// Power-up carrier cycle: red 8 frames, silver 8 frames.
const WITH_POWER_UP_COLORS: ColorTiming = &[(TankColor::Red, 8), (TankColor::Silver, 8)];

/// Armor flash sequence at two hit points.
const ARMOR_HP_2: ColorTiming = &[
    (TankColor::Green, 3),
    (TankColor::Yellow, 1),
    (TankColor::Green, 1),
    (TankColor::Yellow, 1),
];

/// Armor flash sequence at three hit points.
const ARMOR_HP_3: ColorTiming = &[
    (TankColor::Silver, 3),
    (TankColor::Yellow, 1),
    (TankColor::Silver, 1),
    (TankColor::Yellow, 1),
];

/// Armor flash sequence at four hit points.
const ARMOR_HP_4: ColorTiming = &[
    (TankColor::Silver, 3),
    (TankColor::Green, 1),
    (TankColor::Silver, 1),
    (TankColor::Green, 1),
];

/// Color at an elapsed time inside a timing sequence.
///
/// A negative elapsed time keeps a negative remainder and therefore returns
/// the first entry, matching the original modulo semantics.
fn pick_color(timing: ColorTiming, elapsed: f64) -> TankColor {
    let period: f64 = timing.iter().map(|(_, frames)| frame(*frames)).sum();
    let mut t = elapsed % period;
    for (color, frames) in timing {
        t -= frame(*frames);
        if t < 0.0 {
            return *color;
        }
    }
    timing[timing.len() - 1].0
}

/// Color a tank is drawn with at a time.
///
/// Players keep their color. Bots carrying a power-up alternate red/silver;
/// armor bots flash by remaining hp. The cycle starts when the tank entered the
/// field (`born_at`).
pub fn tank_color(tank: &Tank, time: f64) -> TankColor {
    if tank.side == TankSide::Player {
        return tank.color;
    }
    let elapsed = time - tank.born_at;
    if tank.with_power_up {
        return pick_color(WITH_POWER_UP_COLORS, elapsed);
    }
    let armor = if tank.level == TankLevel::Armor {
        match tank.hp {
            2 => Some(ARMOR_HP_2),
            3 => Some(ARMOR_HP_3),
            4 => Some(ARMOR_HP_4),
            _ => None,
        }
    } else {
        None
    };
    armor.map_or(tank.color, |timing| pick_color(timing, elapsed))
}

/// Player basic tank.
fn draw_player_basic(canvas: &mut PixelCanvas, scheme: &TankScheme, first: bool) {
    let TankScheme { a, b, c } = *scheme;
    let pixels = scheme.pixels();
    canvas.rect(1, 5, 3, 9, a);
    canvas.rect(2, 5, 1, 9, b);
    if first {
        canvas.bitmap(&["abb"], &pixels, 1, 4);
        canvas.bitmap(&["abb"], &pixels, 1, 14);
        for i in 0..5 {
            canvas.rect(1, 5 + 2 * i, 2, 1, c);
        }
    } else {
        canvas.bitmap(&["acc"], &pixels, 1, 4);
        canvas.bitmap(&["bcc"], &pixels, 1, 14);
        for i in 0..4 {
            canvas.rect(1, 6 + 2 * i, 2, 1, c);
        }
    }
    canvas.rect(11, 4, 3, 11, c);
    canvas.pixel(11, 4, a);
    if first {
        for i in 0..6 {
            canvas.rect(12, 4 + 2 * i, 2, 1, b);
        }
    } else {
        for i in 0..5 {
            canvas.rect(12, 5 + 2 * i, 2, 1, b);
        }
    }
    canvas.path("M4,7 h1 v-1 h1 v2 h-1 v3 h1 v1 h1 v1 h-2 v-1 h-1 v-5", a);
    canvas.pixel(4, 12, c);
    canvas.path(
        "M6,6 h1 v1 h3 v1 h1 v4 h-1 v1 h-3 v-1 h-1 v-1 h-1 v-3 h1 v-2",
        b,
    );
    canvas.pixel(10, 12, c);
    canvas.rect(5, 13, 5, 1, c);
    canvas.rect(8, 6, 2, 1, c);
    canvas.pixel(10, 7, c);
    canvas.path("M6,8 h2 v1 h-1 v2 h-1 v-3", a);
    canvas.path("M8,9 h1 v3 h-2 v-1 h1 v-2", c);
    canvas.rect(7, 2, 1, 5, a);
}

/// Player fast tank.
fn draw_player_fast(canvas: &mut PixelCanvas, scheme: &TankScheme, first: bool) {
    let TankScheme { a, b, c } = *scheme;
    let pixels = scheme.pixels();
    canvas.rect(1, 5, 3, 11, a);
    canvas.rect(2, 5, 2, 11, b);
    canvas.pixel(3, 5, a);
    canvas.pixel(3, 14, a);
    if first {
        canvas.bitmap(&["abb"], &pixels, 1, 4);
        canvas.bitmap(&["ccc"], &pixels, 1, 15);
        for i in 0..5 {
            canvas.rect(1, 5 + 2 * i, 2, 1, c);
        }
    } else {
        canvas.bitmap(&["bcc"], &pixels, 1, 4);
        canvas.bitmap(&["abb"], &pixels, 1, 15);
        for i in 0..5 {
            canvas.rect(1, 6 + 2 * i, 2, 1, c);
        }
    }
    canvas.rect(11, 4, 3, 12, c);
    canvas.pixel(11, 4, a);
    if first {
        for i in 0..6 {
            canvas.rect(12, 4 + 2 * i, 2, 1, b);
        }
    } else {
        for i in 0..6 {
            canvas.rect(12, 5 + 2 * i, 2, 1, b);
        }
        canvas.pixel(11, 15, b);
    }
    canvas.path("M4,5 h2 v3 h-1 v5 h1 v1 h-2 v-9", a);
    canvas.rect(6, 4, 1, 2, c);
    canvas.path("M8,4 h1 v1 h2 v10 h-7 v-1 h5 v-1 h1 v-5 h-1 v-2 h-1 v-2", c);
    canvas.path(
        "M6,6 h1 v1 h1 v-1 h1 v2 h1 v5 h-1 v1 h-3 v-1 h-1 v-5 h1 v-2",
        b,
    );
    canvas.path("M6,8 h2 v1 h-1 v3 h-1 v-4", a);
    canvas.path("M8,9 h1 v4 h-2 v-1 h1 v-3", c);
    canvas.rect(7, 0, 1, 7, a);
}

/// Player power tank.
fn draw_player_power(canvas: &mut PixelCanvas, scheme: &TankScheme, first: bool) {
    let TankScheme { a, b, c } = *scheme;
    let pixels = scheme.pixels();
    canvas.rect(1, 3, 1, 12, a);
    canvas.rect(2, 3, 2, 12, b);
    if first {
        canvas.bitmap(&["bcc"], &pixels, 1, 3);
        for i in 0..5 {
            canvas.rect(1, 5 + 2 * i, 1, 1, c);
        }
    } else {
        canvas.bitmap(&["aaa"], &pixels, 1, 3);
        for i in 0..5 {
            canvas.rect(1, 4 + 2 * i, 1, 1, c);
        }
    }
    canvas.rect(11, 3, 3, 12, c);
    if first {
        canvas.bitmap(&["a"], &pixels, 11, 3);
        for i in 0..6 {
            canvas.rect(13, 4 + 2 * i, 1, 1, b);
        }
    } else {
        canvas.bitmap(&["ab"], &pixels, 11, 3);
        for i in 0..6 {
            canvas.rect(13, 3 + 2 * i, 1, 1, b);
        }
    }
    canvas.path("M3,5 h2 v1 h-1 v5 h1 v1 h1 v1 h-2 v-1 h-1 v-7", a);
    canvas.pixel(4, 4, c);
    canvas.rect(5, 3, 1, 2, a);
    canvas.rect(6, 3, 1, 2, c);
    canvas.path("M8,3 h2 v1 h1 v2 h-1 v-1 h-2 v-2", c);
    canvas.path("M10,11 h1 v3 h-7 v-1 h5 v-1 h1 v-1 h1", c);
    canvas.path(
        "M5,5 h5 v1 h1 v5 h-1 v1 h-1 v1 h-3 v-1 h-1 v-1 h-1 v-5 h1 v-1",
        b,
    );
    canvas.path("M6,6 h2 v1 h-1 v4 h-1 v-5", a);
    canvas.path("M8,7 h1 v5 h-2 v-1 h1 v-4", c);
    canvas.path("M6,0 h3 v2 h-1 v3 h-1 v-3 h-1 v-2", a);
    canvas.path("M8,0 h1 v2 h-2 v-1 h1 v-1", b);
}

/// Player armor tank.
fn draw_player_armor(canvas: &mut PixelCanvas, scheme: &TankScheme, first: bool) {
    let TankScheme { a, b, c } = *scheme;
    let pixels = scheme.pixels();
    canvas.rect(1, 1, 1, 14, a);
    canvas.rect(2, 1, 2, 14, b);
    if first {
        for i in 0..7 {
            canvas.rect(1, 2 * i + 2, 1, 1, c);
        }
        canvas.rect(2, 14, 2, 1, c);
    } else {
        canvas.bitmap(&["bcc"], &pixels, 1, 1);
        for i in 0..6 {
            canvas.rect(1, 2 * i + 3, 1, 1, c);
        }
    }
    canvas.rect(12, 1, 3, 14, b);
    canvas.pixel(12, 1, a);
    if first {
        for i in 0..6 {
            canvas.rect(14, 2 * i + 2, 1, 1, c);
        }
        canvas.rect(13, 14, 2, 1, c);
    } else {
        for i in 0..7 {
            canvas.rect(14, 2 * i + 1, 1, 1, c);
        }
        canvas.pixel(13, 1, c);
    }
    canvas.path("M4,2 h3 v-2 h2 v2 h3 v3 h-1 v7 h-7 v-10", b);
    canvas.path("M3,2 h3 v3 h1 v-5 h1 v6 h-3 v6 h-1 v-9 h-1 v-1", a);
    canvas.rect(9, 2, 1, 3, c);
    canvas.path("M6,7 h3 v1 h-2 v2 h-1 v-3", a);
    canvas.path("M9,8 h1 v3 h-3 v-1 h2 v-2", c);
    canvas.path("M12,3 h1 v10 h-1 v-1 h-1 v-7 h1 v-2", c);
    canvas.path("M4,12 h7 v1 h1 v1 h-9 v-1 h1 v-1", c);
    canvas.pixel(11, 12, b);
    canvas.pixel(12, 13, b);
    canvas.pixel(13, 2, c);
    canvas.pixel(12, 14, c);
    canvas.pixel(13, 13, c);
}

/// Bot basic tank.
fn draw_bot_basic(canvas: &mut PixelCanvas, scheme: &TankScheme, first: bool) {
    let TankScheme { a, b, c } = *scheme;
    let pixels = scheme.pixels();
    canvas.rect(1, 3, 1, 11, a);
    canvas.rect(2, 3, 2, 11, b);
    if first {
        for i in 0..5 {
            canvas.rect(1, 2 * i + 4, 2, 1, c);
        }
    } else {
        canvas.bitmap(&["bcc"], &pixels, 1, 3);
        for i in 0..5 {
            canvas.rect(1, 2 * i + 5, 2, 1, c);
        }
    }
    canvas.rect(11, 3, 3, 11, b);
    canvas.pixel(11, 3, a);
    if first {
        for i in 0..5 {
            canvas.rect(12, 2 * i + 4, 2, 1, c);
        }
        canvas.pixel(7, 14, b);
    } else {
        for i in 0..6 {
            canvas.rect(12, 2 * i + 3, 2, 1, c);
        }
        canvas.pixel(7, 14, c);
    }
    canvas.path("M5,4 h1 v3 h-1 v4 h1 v2 h-1 v-1 h-1 v-7 h1 v-1", a);
    canvas.path(
        "M8,3 h1 v1 h1 v1 h1 v7 h-1 v1 h-1 v1 h-3 v-1 h2 v-1 h1 v-1 h1 v-4 h-1 v-1 h-1 v-3",
        c,
    );
    canvas.path(
        "M6,3 h1 v3 h2 v1 h1 v4 h-1 v1 h-1 v1 h-2 v-2 h-1 v-4 h1 v-4",
        b,
    );
    canvas.path("M7,7 h1 v2 h-1 v1 h-1 v-2 h1 v-1", c);
    canvas.path("M8,8 h1 v2 h-2 v-1 h1 v-1", a);
    canvas.rect(7, 0, 1, 6, a);
}

/// Bot fast tank.
fn draw_bot_fast(canvas: &mut PixelCanvas, scheme: &TankScheme, first: bool) {
    let TankScheme { a, b, c } = *scheme;
    canvas.rect(1, 2, 2, 3, c);
    canvas.rect(1, 7, 2, 3, c);
    canvas.rect(1, 12, 2, 3, c);
    if first {
        for i in 0..3 {
            canvas.rect(1, 5 * i + 2, 1, 1, b);
        }
    } else {
        for i in 0..3 {
            canvas.rect(1, 5 * i + 3, 1, 1, b);
        }
    }
    canvas.rect(12, 2, 2, 3, c);
    canvas.rect(12, 7, 2, 3, c);
    canvas.rect(12, 12, 2, 3, c);
    if first {
        for i in 0..3 {
            canvas.rect(12, 5 * i + 2, 1, 1, b);
        }
        canvas.pixel(7, 14, a);
    } else {
        for i in 0..3 {
            canvas.rect(12, 5 * i + 3, 1, 1, b);
        }
        canvas.pixel(7, 14, b);
    }
    canvas.path("M4,2 h2 v4 h-1 v5 h1 v1 h3 v1 h-5 v1 h-1 v-11 h1 v-1", a);
    canvas.pixel(9, 11, a);
    canvas.path("M3,4 h1 v1 h1 v1 h-1 v6 h2 v1 h-2 v1 h-1 v-10", b);
    canvas.rect(6, 2, 1, 3, c);
    canvas.path(
        "M8,2 h1 v2 h2 v11 h-3 v-1 h-1 v1 h-3 v-2 h5 v-1 h1 v-6 h-1 v-1 h-1 v-3",
        c,
    );
    canvas.rect(9, 2, 2, 2, b);
    canvas.rect(11, 3, 1, 11, b);
    canvas.path(
        "M6,5 h1 v1 h1 v-1 h1 v1 h1 v5 h-1 v1 h-3 v-1 h-1 v-5 h1 v-1",
        b,
    );
    canvas.path("M7,7 h1 v2 h-1 v1 h-1 v-2 h1 v-1", c);
    canvas.path("M8,8 h1 v2 h-2 v-1 h1 v-1", a);
    canvas.rect(7, 0, 1, 6, a);
}

/// Bot power tank.
fn draw_bot_power(canvas: &mut PixelCanvas, scheme: &TankScheme, first: bool) {
    let TankScheme { a, b, c } = *scheme;
    let pixels = scheme.pixels();
    canvas.rect(1, 3, 1, 12, a);
    canvas.rect(2, 3, 2, 12, b);
    if first {
        for i in 0..6 {
            canvas.rect(1, 2 * i + 4, 2, 1, c);
        }
    } else {
        canvas.bitmap(&["bcc"], &pixels, 1, 3);
        for i in 0..5 {
            canvas.rect(1, 2 * i + 5, 2, 1, c);
        }
    }
    canvas.rect(11, 3, 3, 12, b);
    canvas.pixel(11, 3, a);
    if first {
        for i in 0..6 {
            canvas.rect(12, 2 * i + 4, 2, 1, c);
        }
        canvas.pixel(7, 14, a);
    } else {
        for i in 0..6 {
            canvas.rect(12, 2 * i + 3, 2, 1, c);
        }
        canvas.pixel(7, 14, b);
    }
    canvas.path("M5,4 h1 v3 h-1 v4 h1 v1 h1 v2 h-2 v-2 h-1 v-7 h1 v-1", a);
    canvas.pixel(6, 14, b);
    canvas.path(
        "M6,3 h1 v3 h2 v1 h1 v4 h-1 v1 h-1 v1 h-1 v-1 h-1 v-1 h-1 v-4 h1 v-4",
        b,
    );
    canvas.path(
        "M8,3 h1 v1 h1 v1 h1 v7 h-1 v2 h-1 v1 h-1 v-1 h-1 v-1 h1 v-1 h1 v-1 h1 v-4 h-1 v-1 h-1 v-3",
        c,
    );
    canvas.path("M7,7 h1 v2 h-1 v1 h-1 v-2 h1 v-1", c);
    canvas.path("M8,8 h1 v2 h-2 v-1 h1 v-1", a);
    canvas.path("M6,0 h2 v6 h-1 v-5 h-1 v-1", a);
    canvas.pixel(8, 0, b);
}

/// Bot armor tank.
fn draw_bot_armor(canvas: &mut PixelCanvas, scheme: &TankScheme, first: bool) {
    let TankScheme { a, b, c } = *scheme;
    let pixels = scheme.pixels();
    canvas.rect(1, 0, 1, 15, a);
    canvas.rect(2, 0, 2, 15, b);
    if first {
        for i in 0..7 {
            canvas.rect(1, 2 * i + 1, 2, 1, c);
        }
    } else {
        canvas.bitmap(&["bc"], &pixels, 1, 0);
        for i in 0..7 {
            canvas.rect(1, 2 * i + 2, 2, 1, c);
        }
    }
    canvas.rect(11, 0, 3, 15, b);
    canvas.pixel(11, 0, a);
    canvas.pixel(11, 14, c);
    if first {
        for i in 0..7 {
            canvas.rect(12, 2 * i + 1, 2, 1, c);
        }
        canvas.pixel(7, 14, b);
    } else {
        for i in 0..8 {
            canvas.rect(12, 2 * i, 2, 1, c);
        }
        canvas.pixel(7, 14, a);
    }
    canvas.path("M4,1 h2 v-1 h3 v1 h2 v4 h-1 v7 h-5 v1 h-1 v-12", b);
    canvas.path(
        "M6,0 h2 v6 h1 v-2 h1 v3 h-5 v5 h-1 v-9 h1 v2 h1 v1 h1 v-4 h-1 v-2",
        a,
    );
    canvas.pixel(5, 1, c);
    canvas.pixel(9, 1, c);
    canvas.rect(8, 2, 1, 4, c);
    canvas.path("M11,3 h1 v10 h-1 v-1 h-1 v-7 h1 v-2", c);
    canvas.path("M4,13 h1 v-1 h5 v1 h1 v1 h-7 v-1", c);
    canvas.pixel(10, 12, b);
    canvas.path("M7,7 h1 v2 h-1 v1 h-1 v-2 h1 v-1", c);
    canvas.path("M8,8 h1 v2 h-2 v-1 h1 v-1", a);
}

#[cfg(test)]
#[path = "../../tests/unit/tank.rs"]
mod tests;
