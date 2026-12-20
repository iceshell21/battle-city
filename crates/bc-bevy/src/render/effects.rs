//! Effect sprite art: bullets and spawn stars.

use bevy::prelude::*;

use super::draw::PixelCanvas;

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

#[cfg(test)]
#[path = "../../tests/unit/effects.rs"]
mod tests;
