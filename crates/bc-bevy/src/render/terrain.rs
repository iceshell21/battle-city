//! Terrain sprite art: brick, steel, river, forest, snow and eagle.

use bevy::prelude::*;

use super::draw::{ColorScheme, PixelCanvas};

/// Base brick color.
pub const BRICK_BASE: Color = Color::srgb_u8(0x63, 0x63, 0x63);
/// Dark red brick body.
pub const BRICK_RED: Color = Color::srgb_u8(0x6b, 0x08, 0x00);
/// Orange brick highlight.
pub const BRICK_ORANGE: Color = Color::srgb_u8(0x9c, 0x4a, 0x00);
/// Steel base.
pub const STEEL_LIGHT: Color = Color::srgb_u8(0xad, 0xad, 0xad);
/// White.
pub const WHITE: Color = Color::srgb_u8(0xff, 0xff, 0xff);
/// Dark gray bevel and outlines.
pub const GRAY_DARK: Color = Color::srgb_u8(0x63, 0x63, 0x63);
/// River water.
pub const RIVER_BLUE: Color = Color::srgb_u8(0x42, 0x42, 0xff);
/// River highlight.
pub const RIVER_HIGHLIGHT: Color = Color::srgb_u8(0xb5, 0xef, 0xef);
/// Forest light green.
pub const FOREST_LIGHT: Color = Color::srgb_u8(0x8c, 0xd6, 0x00);
/// Forest dark green.
pub const FOREST_DARK: Color = Color::srgb_u8(0x00, 0x52, 0x08);
/// Forest mid green.
pub const FOREST_MID: Color = Color::srgb_u8(0x08, 0x4a, 0x00);
/// Snow white.
pub const SNOW_WHITE: Color = Color::srgb_u8(0xff, 0xff, 0xff);
/// Snow gray.
pub const SNOW_GRAY: Color = Color::srgb_u8(0xad, 0xad, 0xad);
/// Snow shadow.
pub const SNOW_SHADOW: Color = Color::srgb_u8(0x63, 0x63, 0x63);
/// Eagle accent red.
pub const EAGLE_RED: Color = Color::srgb_u8(0x6b, 0x08, 0x00);
/// Eagle rubble orange.
pub const EAGLE_ORANGE: Color = Color::srgb_u8(0x9c, 0x4a, 0x00);

/// River highlight coordinates of each frame inside one 8x8 part.
const RIVER_HIGHLIGHTS: [&[(i32, i32)]; 2] = [
    &[
        (5, 0),
        (0, 2),
        (1, 3),
        (4, 3),
        (3, 4),
        (5, 4),
        (1, 6),
        (2, 7),
        (6, 7),
    ],
    &[
        (7, 0),
        (1, 1),
        (2, 2),
        (3, 3),
        (6, 3),
        (7, 4),
        (3, 5),
        (2, 6),
        (4, 6),
        (0, 7),
    ],
];
/// 8x8 forest character grid, stamped at the four corners.
const FOREST_GRID: [&str; 8] = [
    "dbbbcbad", "bbcacaca", "bbbccaaa", "cbbaabca", "bbacaaac", "bcbaaaaa", "aaaaacaa", "daacaaad",
];
/// Eagle accent pixels.
const EAGLE_POINTS: [(i32, i32); 7] = [(8, 3), (3, 6), (4, 7), (6, 8), (9, 8), (11, 7), (12, 6)];

/// Brick shape of one 4x4 sub-cell: checkerboard over row and column.
pub fn brick_shape(row: usize, col: usize) -> bool {
    (row + col).is_multiple_of(2)
}

/// Atlas key of a brick sub-cell.
pub fn brick_shape_key(row: usize, col: usize) -> String {
    format!("brick/{}", brick_shape(row, col))
}

/// Paints the 4x4 brick sprite.
pub fn draw_brick(canvas: &mut PixelCanvas, shape: bool) {
    canvas.rect(0, 0, 4, 4, BRICK_BASE);
    if shape {
        canvas.rect(0, 0, 4, 3, BRICK_RED);
        canvas.rect(0, 1, 4, 2, BRICK_ORANGE);
    } else {
        canvas.rect(1, 0, 3, 3, BRICK_RED);
        canvas.rect(2, 1, 2, 2, BRICK_ORANGE);
    }
}

/// Paints the 8x8 steel sprite.
pub fn draw_steel(canvas: &mut PixelCanvas) {
    canvas.rect(0, 0, 8, 8, STEEL_LIGHT);
    canvas.rect(2, 2, 4, 4, WHITE);
    canvas.path("M6,2 h1 v-1 h1 v7 h-7 v-1 h1 v-1 h4 v-4", GRAY_DARK);
}

/// Paints one 8x8 river part.
fn draw_river_part(canvas: &mut PixelCanvas, shape: usize, dx: i32, dy: i32) {
    canvas.rect(dx, dy, 8, 8, RIVER_BLUE);
    if let Some(highlights) = RIVER_HIGHLIGHTS.get(shape) {
        for (x, y) in *highlights {
            canvas.pixel(dx + x, dy + y, RIVER_HIGHLIGHT);
        }
    }
}

/// Paints the 16x16 river sprite of one animation frame.
pub fn draw_river(canvas: &mut PixelCanvas, shape: usize) {
    for (dx, dy) in [(0, 0), (8, 0), (8, 8), (0, 8)] {
        draw_river_part(canvas, shape, dx, dy);
    }
}

/// Scheme of the forest character grid.
fn forest_scheme() -> ColorScheme {
    ColorScheme::from([('a', FOREST_LIGHT), ('b', FOREST_DARK), ('c', FOREST_MID)])
}

/// Paints the 16x16 forest sprite.
pub fn draw_forest(canvas: &mut PixelCanvas) {
    let scheme = forest_scheme();
    for (dx, dy) in [(0, 0), (8, 0), (0, 8), (8, 8)] {
        canvas.bitmap(&FOREST_GRID, &scheme, dx, dy);
    }
}

/// Paints one 8x8 snow part.
fn draw_snow_part(canvas: &mut PixelCanvas, dx: i32, dy: i32) {
    canvas.rect(dx, dy, 8, 8, SNOW_GRAY);
    canvas.pixel(dx, dy, SNOW_SHADOW);
    canvas.pixel(dx + 3, dy, SNOW_WHITE);
    canvas.pixel(dx + 4, dy, SNOW_SHADOW);
    canvas.pixel(dx, dy + 3, SNOW_WHITE);
    canvas.pixel(dx, dy + 4, SNOW_SHADOW);
    for t in 0..8 {
        canvas.pixel(dx + t, dy + 7 - t, SNOW_WHITE);
    }
    for t in 0..7 {
        canvas.pixel(dx + 1 + t, dy + 7 - t, SNOW_SHADOW);
    }
    for t in 0..4 {
        canvas.pixel(dx + 4 + t, dy + 7 - t, SNOW_WHITE);
    }
    for t in 0..3 {
        canvas.pixel(dx + 5 + t, dy + 7 - t, SNOW_SHADOW);
    }
}

/// Paints the 16x16 snow sprite.
pub fn draw_snow(canvas: &mut PixelCanvas) {
    for (dx, dy) in [(0, 0), (8, 0), (8, 8), (0, 8)] {
        draw_snow_part(canvas, dx, dy);
    }
}

/// Paints the intact 16x16 eagle sprite.
pub fn draw_eagle_initial(canvas: &mut PixelCanvas) {
    canvas.path(
        "M0,1 h2 v1 h1 v1 h1 v2 h2 v1 h1 v-3 h-1 v-1 h3 v1 h1 v1 h-1 v2 h1 v-1 h2 v-2 h1 v-1 h1 v-1 h2 v1 h-1 v1 h1 v1 h-1 v1 h1 v1 h-2 v1 h1 v1 h-1 v2 h-1 v1 h-3 v-1 h-1 v2 h1 v1 h2 v2 h-2 v-1 h-1 v1 h-2 v-1 h-1 v1 h-2 v-2 h2 v-1 h1 v-2 h-1 v1 h-3 v-1 h-1 v-2 h-1 v-1 h1 v-1 h-2 v-1 h1 v-1 h-1 v-1 h1 v-1 h-1 v-1",
        GRAY_DARK,
    );
    for (x, y) in EAGLE_POINTS {
        canvas.pixel(x, y, EAGLE_RED);
    }
}

/// Paints the broken 16x16 eagle sprite.
pub fn draw_eagle_broken(canvas: &mut PixelCanvas) {
    canvas.path(
        "M1,8 h1 v-2 h1 v-1 h1 v-2 h1 v-1 h1 v2 h-1 v1 h-1 v2 h-1 v2 h-1 v7 h-1 v-8",
        EAGLE_ORANGE,
    );
    canvas.path(
        "M7,3 h1 v1 h1 v1 h1 v1 h3 v1 h1 v2 h1 v2 h-1 v2 h-1 v-4 h-1 v2 h-1 v-1 h-2 v1 h-1 v2 h-1 v-1 h-2 v-1 h-2 v-1 h1 v-3 h1 v-2 h1 v-1 h1 v-1",
        GRAY_DARK,
    );
}

#[cfg(test)]
#[path = "../../tests/unit/terrain.rs"]
mod tests;
