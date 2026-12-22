//! Effect sprite art: bullets, explosions, power-ups, spawn stars and score
//! popups.

use bc_core::entities::flicker::FlickerShape;
use bc_core::types::ExplosionShape;
use bevy::prelude::*;

use super::draw::{ColorScheme, PixelCanvas};

/// Atlas key of an explosion shape.
pub fn explosion_key(shape: ExplosionShape) -> &'static str {
    match shape {
        ExplosionShape::Small0 => "explosion/s0",
        ExplosionShape::Small1 => "explosion/s1",
        ExplosionShape::Small2 => "explosion/s2",
        ExplosionShape::Big0 => "explosion/b0",
        ExplosionShape::Big1 => "explosion/b1",
    }
}

/// Atlas key of a spawn-star shape.
pub fn flicker_key(shape: FlickerShape) -> &'static str {
    match shape {
        FlickerShape::Zero => "flicker/0",
        FlickerShape::One => "flicker/1",
        FlickerShape::Two => "flicker/2",
        FlickerShape::Three => "flicker/3",
    }
}

/// Bullet color.
pub const BULLET_COLOR: Color = Color::srgb_u8(0xad, 0xad, 0xad);
/// Spawn-star color.
pub const FLICKER_COLOR: Color = Color::WHITE;

/// Rectangles of each spawn-star shape, as `(x, y, width, height)`.
const FLICKER_SHAPES: [&[(i32, i32, u32, u32)]; 4] = [
    &[(3, 7, 9, 1), (6, 6, 3, 3), (7, 3, 1, 9)],
    &[(2, 7, 11, 1), (5, 6, 5, 3), (6, 5, 3, 5), (7, 2, 1, 11)],
    &[(1, 7, 13, 1), (4, 6, 7, 3), (6, 4, 3, 7), (7, 1, 1, 13)],
    &[
        (0, 7, 15, 1),
        (3, 6, 9, 3),
        (5, 5, 5, 5),
        (6, 3, 3, 9),
        (7, 0, 1, 15),
    ],
];

/// Paints the 3x3 bullet sprite.
pub fn draw_bullet(canvas: &mut PixelCanvas) {
    canvas.rect(0, 0, 3, 3, BULLET_COLOR);
}

/// Paints one 16x16 spawn-star shape.
pub fn draw_flicker(canvas: &mut PixelCanvas, shape: usize) {
    if let Some(rects) = FLICKER_SHAPES.get(shape) {
        for (x, y, width, height) in *rects {
            canvas.rect(*x, *y, *width, *height, FLICKER_COLOR);
        }
    }
}

/// Helmet shield color.
pub const HELMET_COLOR: Color = Color::WHITE;

/// Corner path of each helmet blink frame.
const HELMET_CORNERS: [&str; 2] = [
    "M0,8 v-2 h1 v-1 h1 v-1 h2 v-2 h1 v-1 h1 v-1 h2 v1 h-2 v1 h-1 v2 h-1 v1 h-2 v1 h-1 v2 h-1",
    "M0,2 h1 v-1 h1 v-1 h2 v1 h1 v1 h2 v1 h1 v1 h-1 v-1 h-2 v-1 h-1 v-1 h-2 v1 h-1 v2 h1 v1 h1 v2 h1 v1 h-1 v-1 h-1 v-2 h-1 v-1 h-1 v-2",
];

/// Corner placements of one frame: rotation in degrees and translation.
const HELMET_PLACEMENTS: [(f64, i32, i32); 4] =
    [(0.0, 0, 0), (90.0, 16, 0), (180.0, 16, 16), (270.0, 0, 16)];

/// Paints one 16x16 helmet shield frame.
pub fn draw_helmet(canvas: &mut PixelCanvas, index: usize) {
    let Some(path) = HELMET_CORNERS.get(index) else {
        return;
    };
    for (degrees, dx, dy) in HELMET_PLACEMENTS {
        canvas.path_with_transform(path, HELMET_COLOR, degrees, dx, dy);
    }
}

/// Explosion palette: `W` white-hot, `P` purple smoke, `R` red core; a space
/// is transparent and therefore not in the scheme.
fn explosion_scheme() -> ColorScheme {
    let mut scheme = ColorScheme::new();
    scheme.insert('W', Color::srgb_u8(0xff, 0xff, 0xfe));
    scheme.insert('P', Color::srgb_u8(0x59, 0x0d, 0x79));
    scheme.insert('R', Color::srgb_u8(0xb5, 0x31, 0x21));
    scheme
}

/// Small explosion frame `s0`: 15 rows, the bottom row is transparent.
const EXPLOSION_S0: &[&str] = &[
    "",
    "",
    "       W     W",
    "   W   W  W W",
    "   PWW PW WWP",
    "    PPWWPPWP",
    "     PWRWRWPWW",
    "   WWWPWR RPP",
    "     PW RRWP",
    "     WWRWPRWP",
    "    WP WPWWPWP",
    "   WP PW PW  W",
    "      W   P",
    "",
    "",
];

/// Small explosion frame `s1`: 16 rows.
const EXPLOSION_S1: &[&str] = &[
    "",
    "      P   W",
    " W  P WP WP   W",
    " PWW  PW WP WWP",
    "  PPWPPWWWPWPP",
    "   PWRWWWPRWW P",
    " P  PWR RWWPP",
    "   WWWWRRR PWWW",
    "WW WPW RR WWPP",
    "  PPWWPRRRWPP P",
    "    WRWP PWRW",
    "  P PWRWWWRPWW",
    "   PWPWPPWW PPW",
    "   WPPWP PW   P",
    "  WP  W P PP",
    "",
];

/// Small explosion frame `s2`: 15 rows, the bottom row is transparent.
const EXPLOSION_S2: &[&str] = &[
    "    P P    P  P",
    " W   W  W P  WP",
    " PPWW  WW   WP",
    "  PPWPPWPP WWP",
    "   PRWWWWPWWPP P",
    " W PWWRW WWRP",
    "WWWW WR  RWWWWWW",
    " PPPWWPR RWPPP",
    "   PPP WR PPWW",
    " WPPWWPW WRWPPW",
    "  WWWRWPWPWW",
    " PWPPWPWWPPWW P",
    " WP  P PWP PPW",
    "WP  P   W    PW",
    "        W P   P",
];

/// Big explosion frame `b0`: 32 rows of 32 cells.
const EXPLOSION_B0: &[&str] = &[
    "",
    "                     W       W",
    "  W       W          W       W",
    "   W  W  W   PPP WWP  W     W",
    "    P  W   WWWPPPWWPP W W  P",
    "     W P  WPWWW W  WPPW W WW",
    "      W   WWPW WPPP WWWW W",
    "    WW   WWWWWWWWWPWWWWWW W",
    "       PPPW  WWWPWWPWW PW    PW",
    "      WPPPWWWWWPWW WW WWPW   W",
    "P    WW WPWWWRWWRWWWPWWWPWWW",
    " WP PW WWWRRWWWWRPWWWPWPW WPW",
    "  W WW WWWWRRWRWRWWRRPWW WPPW",
    " W   WW WPWRWRRRRRRWRWWWW WW",
    "  W WPWWPPWWRWRWWRWRPWWWWW WW",
    "    PP PWPWWRRWP WRWWWW W WPP",
    "      WWPWRRRW WPW RW PWWW PP",
    "     WWWWWWWRRWRPRRRWPPPWWWP  W",
    "     WW WWWWRWRRPRWWRWW WWPP   W",
    "    PW WWPWRWWWRWRPWWWWWPPPP",
    "    PPWPPPWWWWPRRWWWWPWWW P W",
    "  W  PPPPWWWWPPWRWWWWWPWW WW",
    "   W    PW WPPWWWW WW PW WP",
    "        WW WWW WWWW  PPWWPP",
    "      WP WW W PPWWWWPPWW P",
    "     P W WWWWWPP  PPP W W WW",
    "    W      PPPP         W  P",
    "   W     W        W  W     WP",
    "  P        W       PWP      WP",
    "  W                W W       W",
    "",
    "",
];

/// Big explosion frame `b1`: 32 rows of 32 cells.
const EXPLOSION_B1: &[&str] = &[
    "W",
    "PW   W             PPWW       W",
    " PW   P     WPPP PWWWWPP    WP",
    "  PP    WW WWWP PWWW  WPP  WP",
    "   PP  WPWWWRWWW WW WP WPP  P",
    "   P  WWPPRPWWWWWWWWWWP WP",
    "      WPWWWWPWWWWWWPPWW WP WW",
    "    PPWWWWWWWWWPPWWWWPWWWPPWWP",
    "    PWWWW WPPWWWWPWWWWWWPPWWPPP",
    "     WW  WWWWWRWWWWRWWWWPWW WPP",
    "   WWW WWWRWWWRRWWRRWRWPWWWW WP",
    "  PWWWWWWWRRRWRWRRRWRWWWWPWW WPW",
    "  WPWW WWWR RRWPRRWRWWWWWPW WPPP",
    "   PW PWWWWRWWR RWRWWWRWPW WPPW",
    "   PP PWWWWRRRRWPRRRWRWWWWWWP",
    " W WWW PWRRRRRWWW WRWWWWWWPPWW",
    " WWWWWWWWWWRRP WWRRRRWWWWPWWWPP",
    "WWWRPWWWWRWRWWRPWWR WRRRWWWWWWP",
    "WWWWPWWWRWWRRRR RRWRWWWWWWW WWPW",
    "PWWPWRWWWWRRWRRWRRRRWWWWWPWW WWP",
    "PPPPWWPPWRRPPWRRRWWRRWWPPWWWW W",
    " PP WWWWWWWWWWRWWWWWWRWWWPWW WPW",
    "     WWWWWWWPWWWWWWPWWWWWWWWW WP",
    "    WW WW WWWWWWW PP WWWWWWWPWPW",
    "    WWW  PPWWWPWWW  WWWP WW  PWW",
    "    WWWWWWPPWWW WWWWPWWPP  WPPW",
    "    PWWWWP WWWW WWWPPPWWPPPPPW",
    "  W  PWPP  PPPWW PPP WRWWPPW",
    "   W  PP      WWW   WWWPP    W",
    "  P P     WP   WWWWWWWPPW  P P",
    " W  P       W   WWPPWPPP    P W",
    "W          W     PPP P         P",
];

/// Paints one explosion frame: `s0`..`s2` on a 16x16 canvas, `b0`/`b1` on a
/// 32x32 canvas. Unknown shapes paint nothing.
pub fn draw_explosion(canvas: &mut PixelCanvas, shape: &str) {
    let grid = match shape {
        "s0" => EXPLOSION_S0,
        "s1" => EXPLOSION_S1,
        "s2" => EXPLOSION_S2,
        "b0" => EXPLOSION_B0,
        "b1" => EXPLOSION_B1,
        _ => return,
    };
    canvas.bitmap(grid, &explosion_scheme(), 0, 0);
}

/// Power-up palette: `w` white bevel, `g` gray shade, `b` teal background; a
/// space is transparent and therefore not in the scheme.
fn power_up_scheme() -> ColorScheme {
    let mut scheme = ColorScheme::new();
    scheme.insert('w', Color::WHITE);
    scheme.insert('g', Color::srgb_u8(0xad, 0xad, 0xad));
    scheme.insert('b', Color::srgb_u8(0x00, 0x42, 0x4a));
    scheme
}

/// Power-up icon `tank`: a tank silhouette in a beveled frame.
const POWER_UP_TANK: &[&str] = &[
    " wwwwwwwwwwwwwg",
    "w             wb",
    "w bbbbbbbbbbbbwb",
    "w bbbbbwgg bbbwb",
    "w bwwwwgggb bbwb",
    "w b    gggb bbwb",
    "w bbbwggbbgb bwb",
    "w bbwgggggbb bwb",
    "w bgbg      g wb",
    "w bggwwwwgggb wb",
    "w b w w w wbg wb",
    "w bb ggggggg bwb",
    "w bbb       bbwb",
    "gwwwwwwwwwwwwwwg",
    " bbbbbbbbbbbbbb",
    "",
];

/// Power-up icon `star`: a shaded five-pointed star.
const POWER_UP_STAR: &[&str] = &[
    " wwwwwwwwwwwwwg",
    "w             wb",
    "w bbbbbw bbbbbwb",
    "w bbbbwwg bbbbwb",
    "w bbbbwwg bbbbwb",
    "w wwwwwggwwww wb",
    "w bgggwgwggg  wb",
    "w bbgwwwwgg  wwb",
    "w bbwwggwwg bbwb",
    "w bgwgg ggwg bwb",
    "w bwgg   ggw bwb",
    "w bg   bb  g bwb",
    "w b  bbbbbb  bwb",
    "gwwwwwwwwwwwwwgb",
    " bbbbbbbbbbbbbb",
    "",
];

/// Power-up icon `grenade`: a cross-hatched pineapple with a fuse.
const POWER_UP_GRENADE: &[&str] = &[
    " wwwwwwwwwwwwwg",
    "w             wb",
    "w bbbwwwgg bbbwb",
    "w bbbwgb  g bbwb",
    "w bbwgggb  g bwb",
    "w bwgbwgbg g bwb",
    "w bg g  g  g bwb",
    "w bwgbwgbg g bwb",
    "w bg g  g  g bwb",
    "w bwgbwgbg g bwb",
    "w bbgb  g bbbbwb",
    "w bbbwgg bbbbbwb",
    "w bbb   bbbbbbwb",
    "gwwwwwwwwwwwwwgb",
    " bbbbbbbbbbbbbb",
    "",
];

/// Power-up icon `timer`: a clock face inside a round bezel.
const POWER_UP_TIMER: &[&str] = &[
    " wwwwwwwwwwwwwg",
    "w             wb",
    "w bbbbwgwg bbbwb",
    "w bbbbg   wg bwb",
    "w bbbgggg    bwb",
    "w bbgwwwwg bbbwb",
    "w bgwwbwwwg bbwb",
    "w bgwwbwwwg bbwb",
    "w bgwwwbwwg bbwb",
    "w b gwwwwg bbbwb",
    "w bb gggg bbbbwb",
    "w bbb    bbbbbwb",
    "w bbbbbbbbbbbbwb",
    "gwwwwwwwwwwwwwgb",
    " bbbbbbbbbbbbbb",
    "",
];

/// Power-up icon `helmet`: a helmet dome.
const POWER_UP_HELMET: &[&str] = &[
    " wwwwwwwwwwwwwg",
    "w             wb",
    "w bbbbbbbbbbbbwb",
    "w bbbbbbbbbbbbwb",
    "w bbbwwwgg bbbwb",
    "w bbwwggggg bbwb",
    "w bbwgggggg bbwb",
    "w bbggggggg bbwb",
    "w bgggggggg bbwb",
    "w b     gggg bwb",
    "w bbbbbb     bwb",
    "w bbbbbbbbbbbbwb",
    "w bbbbbbbbbbbbwb",
    "gwwwwwwwwwwwwwgb",
    " bbbbbbbbbbbbbb",
    "",
];

/// Power-up icon `shovel`: a shovel with handle, blade and highlight.
const POWER_UP_SHOVEL: &[&str] = &[
    " wwwwwwwwwwwwwg",
    "w             wb",
    "w bbbbbbbbwbbbwb",
    "w bbbbbbbbwgbbwb",
    "w bbbbbbbbgggbwb",
    "w bbbbbbbw   bwb",
    "w bbbwbbw bbbbwb",
    "w bbwwgw bbbbbwb",
    "w bwwgbw bbbbbwb",
    "w bwgbggg bbbbwb",
    "w bggggg bbbbbwb",
    "w bgggg bbbbbbwb",
    "w b    bbbbbbbwb",
    "gwwwwwwwwwwwwwgb",
    " bbbbbbbbbbbbbb",
    "",
];

/// Paints one 16x16 power-up icon by name. Unknown names paint nothing.
pub fn draw_power_up(canvas: &mut PixelCanvas, name: &str) {
    let grid = match name {
        "tank" => POWER_UP_TANK,
        "star" => POWER_UP_STAR,
        "grenade" => POWER_UP_GRENADE,
        "timer" => POWER_UP_TIMER,
        "helmet" => POWER_UP_HELMET,
        "shovel" => POWER_UP_SHOVEL,
        _ => return,
    };
    canvas.bitmap(grid, &power_up_scheme(), 0, 0);
}

/// Score popup color.
pub const SCORE_COLOR: Color = Color::WHITE;

/// Rectangle set of the zero glyph, as `(x, y, width, height)`.
const ZERO: &[(i32, i32, u32, u32)] = &[(1, 0, 2, 1), (1, 6, 2, 1), (0, 1, 1, 5), (3, 1, 1, 5)];
/// Rectangle set of the one glyph.
const ONE: &[(i32, i32, u32, u32)] = &[(1, 1, 1, 1), (1, 6, 3, 1), (2, 0, 1, 7)];
/// Rectangle set of the two glyph.
const TWO: &[(i32, i32, u32, u32)] = &[
    (0, 1, 1, 1),
    (1, 0, 2, 1),
    (3, 1, 1, 2),
    (2, 3, 1, 1),
    (1, 4, 1, 1),
    (0, 5, 1, 1),
    (0, 6, 4, 1),
];

/// Fills a rectangle set at an origin.
fn rects(canvas: &mut PixelCanvas, items: &[(i32, i32, u32, u32)], ox: i32, oy: i32) {
    for &(x, y, width, height) in items {
        canvas.rect(ox + x, oy + y, width, height, SCORE_COLOR);
    }
}

/// Fills one of the path-drawn digits (`3`, `4`, `5`) at an origin.
fn draw_path_digit(canvas: &mut PixelCanvas, digit: u32, x: i32, y: i32) {
    let path = match digit {
        3 => format!(
            "M{x},{} h1 v-1 h2 v1 h1 v2 h-1 v1 h1 v2 h-1 v1 h-2 v-1 h-1 v-1 h1 v1 h2 v-2 h-2 v-1 h2 v-2 h-2 v1 h-1 v-1",
            y + 1
        ),
        4 => format!(
            "M{},{} v-1 h1 v-1 h1 v4 h-1 v-2 h-1 v2 h3 v1 h-1 v2 h-1 v-2 h-2 v-3 h1",
            x + 1,
            y + 2
        ),
        5 => format!(
            "M{x},{y} h4 v1 h-3 v1 h2 v1 h1 v3 h-1 v1 h-2 v-1 h-1 v-1 h1 v1 h2 v-3 h-3 v-3"
        ),
        _ => return,
    };
    canvas.path(&path, SCORE_COLOR);
}

/// Paints one digit at a glyph origin.
fn draw_digit(canvas: &mut PixelCanvas, digit: u32, x: i32, y: i32) {
    match digit {
        1 => rects(canvas, ONE, x, y),
        2 => rects(canvas, TWO, x, y),
        3..=5 => draw_path_digit(canvas, digit, x, y),
        _ => {}
    }
}

/// Paints one 16x16 score popup: the hundreds digit at (1,4) and two zeros at
/// (6,4) and (11,4). Only the five supported scores paint anything.
pub fn draw_score(canvas: &mut PixelCanvas, score: u32) {
    if !matches!(score, 100 | 200 | 300 | 400 | 500) {
        return;
    }
    draw_digit(canvas, score / 100, 1, 4);
    rects(canvas, ZERO, 6, 4);
    rects(canvas, ZERO, 11, 4);
}

#[cfg(test)]
#[path = "../../tests/unit/effects.rs"]
mod tests;
