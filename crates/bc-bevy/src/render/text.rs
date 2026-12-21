//! 8x8 pixel bitmap font.
//!
//! Every character occupies an 8x8 cell and advances 8 pixels. Glyphs are
//! painted with the same rect/path primitives as the sprite art; unsupported
//! characters render as blanks. Text is baked onto a canvas, so the HUD can be
//! one image.

use bevy::prelude::*;

use super::draw::PixelCanvas;

/// Width and advance of one character cell in pixels.
pub const GLYPH_SIZE: i32 = 8;

/// Draws one line of text, advancing one 8x8 cell per character.
pub fn draw_text(canvas: &mut PixelCanvas, content: &str, x: i32, y: i32, color: Color) {
    for (index, character) in content.chars().enumerate() {
        draw_glyph(canvas, character, x + GLYPH_SIZE * index as i32, y, color);
    }
}

/// Pixel width of a text line: eight per character.
pub fn text_width(content: &str) -> i32 {
    content.chars().count() as i32 * GLYPH_SIZE
}

/// Whether the font has a glyph for a character.
///
/// Lookup is case-insensitive: uppercase letters map to the lowercase glyphs.
/// Everything else falls back to the blank space glyph.
pub fn supports_char(character: char) -> bool {
    matches!(
        character.to_ascii_lowercase(),
        ' ' | '0'..='9'
            | 'a'..='z'
            | '-'
            | '+'
            | ':'
            | '.'
            | '/'
            | '?'
            | '#'
            | 'Ⅰ'
            | 'Ⅱ'
            | '←'
            | '↑'
            | '→'
            | '↓'
            | '©'
    )
}

/// Default extra space between wrapped lines.
pub const DEFAULT_LINE_SPACING: i32 = 4;

/// Splits content into hard-wrapped lines of at most `max_length` characters.
///
/// Wrapping is by character count, with no word awareness; a zero length
/// produces no lines.
pub fn wrapped_lines(content: &str, max_length: usize) -> Vec<String> {
    if max_length == 0 {
        return Vec::new();
    }
    let characters: Vec<char> = content.chars().collect();
    characters
        .chunks(max_length)
        .map(|chunk| chunk.iter().collect())
        .collect()
}

/// Draws wrapped text: one line every `8 + line_spacing` pixels.
pub fn draw_wrapped_text(
    canvas: &mut PixelCanvas,
    content: &str,
    x: i32,
    y: i32,
    max_length: usize,
    line_spacing: i32,
    color: Color,
) {
    for (index, line) in wrapped_lines(content, max_length).iter().enumerate() {
        draw_text(
            canvas,
            line,
            x,
            y + (GLYPH_SIZE + line_spacing) * index as i32,
            color,
        );
    }
}

/// Draws one line of text at half size, downsampling each cell by two.
pub fn draw_text_half(canvas: &mut PixelCanvas, content: &str, x: i32, y: i32, color: Color) {
    let width = content.chars().count() as u32 * GLYPH_SIZE as u32;
    let mut full = PixelCanvas::new(width, GLYPH_SIZE as u32);
    draw_text(&mut full, content, 0, 0, color);
    canvas.blit_scaled(&full, x, y, 2);
}

/// Paints a path at a cell origin.
fn paint_path(canvas: &mut PixelCanvas, d: &str, x: i32, y: i32, color: Color) {
    canvas.path_with_transform(d, color, 0.0, x, y);
}

/// Draws one glyph at a cell origin; unsupported characters are blank.
fn draw_glyph(canvas: &mut PixelCanvas, character: char, x: i32, y: i32, color: Color) {
    match character.to_ascii_lowercase() {
        ' ' => {}
        '0' => paint_path(
            canvas,
            "M3,0 h3 v1 h1 v1 h1 v3 h-1 v1 h-1 v-4 h-1 v-1 h-2 v-1 M6,7 h-3 v-1 h-1 v-1 h-1 v-3 h1 v-1 h1 v4 h1 v1 h2 v1",
            x,
            y,
            color,
        ),
        '1' => paint_path(
            canvas,
            "M4,0 h2 v6 h2 v1 h-6 v-1 h2 v-4 h-1 v-1 h1 v-1",
            x,
            y,
            color,
        ),
        '2' => paint_path(
            canvas,
            "M2,0 h5 v1 h1 v2 h-1 v1 h-1 v1 h-2 v1 h4 v1 h-7 v-2 h1 v-1 h1 v-1 h2 v-1 h1 v-1 h-3 v1 h-2 v-1 h1 v-1",
            x,
            y,
            color,
        ),
        '3' => paint_path(
            canvas,
            "M2,0 h6 v1 h-1 v1 h-1 v1 h1 v1 h1 v2 h-1 v1 h-5 v-1 h-1 v-1 h2 v1 h3 v-2 h-3 v-1 h1 v-1 h1 v-1 h-3 v-1",
            x,
            y,
            color,
        ),
        '4' => paint_path(
            canvas,
            "M4,0 h3 v4 h-2 v-2 h-1 v1 h-1 v1 h5 v1 h-1 v2 h-2 v-2 h-4 v-2 h1 v-1 h1 v-1 h1 v-1",
            x,
            y,
            color,
        ),
        '5' => paint_path(
            canvas,
            "M1,0 h6 v1 h-4 v1 h4 v1 h1 v3 h-1 v1 h-5 v-1 h-1 v-1 h2 v1 h3 v-3 h-5 v-3",
            x,
            y,
            color,
        ),
        '6' => paint_path(
            canvas,
            "M3,0 h3 v1 h-2 v1 h-1 v4 h3 v-2 h-3 v-1 h4 v1 h1 v2 h-1 v1 h-5 v-1 h-1 v-4 h1 v-1 h1 v-1",
            x,
            y,
            color,
        ),
        '7' => paint_path(
            canvas,
            "M1,0 h7 v2 h-1 v1 h-1 v1 h-1 v3 h-2 v-3 h1 v-1 h1 v-1 h1 v-1 h-3 v1 h-2 v-2",
            x,
            y,
            color,
        ),
        '8' => {
            paint_path(
                canvas,
                "M2,0 h4 v1 h-3 v1 h1 v1 h2 v1 h2 v2 h-1 v1 h-5 v-1 h4 v-1 h-2 v-1 h-2 v-1 h-1 v-2 h1 v-1",
                x,
                y,
                color,
            );
            canvas.rect(x + 6, y + 1, 1, 2, color);
            canvas.rect(x + 1, y + 4, 1, 2, color);
        }
        '9' => paint_path(
            canvas,
            "M2,0 h5 v1 h1 v4 h-1 v1 h-1 v1 h-4 v-1 h3 v-1 h1 v-4 h-3 v2 h3 v1 h-4 v-1 h-1 v-2 h1 v-1",
            x,
            y,
            color,
        ),
        'a' => {
            paint_path(
                canvas,
                "M3,0 h3 v1 h1 v1 h1 v5 h-2 v-5 h-1 v-1 h-1 v1 h-1 v5 h-2 v-5 h1 v-1 h1 v-1",
                x,
                y,
                color,
            );
            canvas.rect(x + 3, y + 4, 3, 1, color);
        }
        'b' => {
            canvas.rect(x + 1, y, 2, 7, color);
            canvas.rect(x + 3, y, 4, 1, color);
            canvas.rect(x + 3, y + 3, 4, 1, color);
            canvas.rect(x + 3, y + 6, 4, 1, color);
            canvas.rect(x + 6, y + 1, 2, 2, color);
            canvas.rect(x + 6, y + 4, 2, 2, color);
        }
        'c' => paint_path(
            canvas,
            "M3,0 h4 v1 h1 v1 h-2 v-1 h-2 v1 h-1 v3 h1 v1 h2 v-1 h2 v1 h-1 v1 h-4 v-1 h-1 v-1 h-1 v-3 h1 v-1 h1 v-1",
            x,
            y,
            color,
        ),
        'd' => {
            canvas.rect(x + 1, y, 2, 7, color);
            canvas.rect(x + 3, y, 3, 1, color);
            canvas.rect(x + 5, y + 1, 2, 1, color);
            canvas.rect(x + 6, y + 2, 2, 3, color);
            canvas.rect(x + 5, y + 5, 2, 1, color);
            canvas.rect(x + 3, y + 6, 3, 1, color);
        }
        'e' => {
            canvas.rect(x + 2, y, 2, 7, color);
            canvas.rect(x + 4, y, 4, 1, color);
            canvas.rect(x + 4, y + 3, 3, 1, color);
            canvas.rect(x + 4, y + 6, 4, 1, color);
        }
        'f' => {
            canvas.rect(x + 1, y, 2, 7, color);
            canvas.rect(x + 3, y, 5, 1, color);
            canvas.rect(x + 3, y + 3, 4, 1, color);
        }
        'g' => paint_path(
            canvas,
            "M3,0 h5 v1 h-4 v1 h-1 v3 h1 v1 h2 v-2 h-1 v-1 h3 v4 h-5 v-1 h-1 v-1 h-1 v-3 h1 v-1 h1 v-1",
            x,
            y,
            color,
        ),
        'h' => {
            canvas.rect(x + 1, y, 2, 7, color);
            canvas.rect(x + 3, y + 3, 3, 1, color);
            canvas.rect(x + 6, y, 2, 7, color);
        }
        'i' => {
            canvas.rect(x + 2, y, 6, 1, color);
            canvas.rect(x + 4, y + 1, 2, 5, color);
            canvas.rect(x + 2, y + 6, 6, 1, color);
        }
        'j' => {
            canvas.rect(x + 6, y, 2, 6, color);
            canvas.rect(x + 1, y + 5, 2, 1, color);
            canvas.rect(x + 2, y + 6, 5, 1, color);
        }
        'k' => paint_path(
            canvas,
            "M1,0 h2 v3 h1 v-1 h1 v-1 h1 v-1 h2 v1 h-1 v1 h-1 v1 h-1 v1 h1 v1 h1 v1 h1 v1 h-3 v-1 h-1 v-1 h-1 v2 h-2 v-7",
            x,
            y,
            color,
        ),
        'l' => {
            canvas.rect(x + 2, y, 2, 6, color);
            canvas.rect(x + 2, y + 6, 6, 1, color);
        }
        'm' => paint_path(
            canvas,
            "M1,0 h2 v1 h1 v1 h1 v-1 h1 v-1 h2 v7 h-2 v-3 h-1 v1 h-1 v-1 h-1 v3 h-2 v-7",
            x,
            y,
            color,
        ),
        'n' => {
            canvas.rect(x + 1, y, 2, 7, color);
            canvas.rect(x + 6, y, 2, 7, color);
            canvas.rect(x + 3, y + 1, 1, 2, color);
            canvas.rect(x + 4, y + 2, 1, 2, color);
            canvas.rect(x + 5, y + 3, 1, 2, color);
        }
        'o' => {
            canvas.rect(x + 2, y, 5, 1, color);
            canvas.rect(x + 2, y + 6, 5, 1, color);
            canvas.rect(x + 1, y + 1, 2, 5, color);
            canvas.rect(x + 6, y + 1, 2, 5, color);
        }
        'p' => {
            canvas.rect(x + 1, y, 2, 7, color);
            canvas.rect(x + 3, y, 4, 1, color);
            canvas.rect(x + 3, y + 4, 4, 1, color);
            canvas.rect(x + 6, y + 1, 2, 3, color);
        }
        'q' => paint_path(
            canvas,
            "M2,0 h5 v1 h1 v4 h-1 v1 h1 v1 h-1 v-1 h-2 v-1 h-1 v-1 h2 v-3 h-3 v5 h3 v1 h-4 v-1 h-1 v-5 h1 v-1",
            x,
            y,
            color,
        ),
        'r' => paint_path(
            canvas,
            "M1,0 h6 v1 h1 v3 h-3 v-1 h1 v-2 h-3 v3 h3 v1 h1 v1 h1 v1 h-3 v-1 h-1 v-1 h-1 v2 h-2 v-7",
            x,
            y,
            color,
        ),
        's' => paint_path(
            canvas,
            "M2,0 h4 v1 h1 v1 h-2 v-1 h-2 v2 h4 v1 h1 v2 h-1 v1 h-5 v-1 h-1 v-1 h2 v1 h3 v-2 h-4 v-1 h-1 v-2 h1 v-1",
            x,
            y,
            color,
        ),
        't' => {
            canvas.rect(x + 2, y, 6, 1, color);
            canvas.rect(x + 4, y + 1, 2, 6, color);
        }
        'u' => {
            canvas.rect(x + 1, y, 2, 6, color);
            canvas.rect(x + 6, y, 2, 6, color);
            canvas.rect(x + 2, y + 6, 5, 1, color);
        }
        'v' => paint_path(
            canvas,
            "M1,0 h2 v3 h1 v1 h1 v-1 h1 v-3 h2 v4 h-1 v1 h-1 v1 h-1 v1 h-1 v-1 h-1 v-1 h-1 v-1 h-1 v-4",
            x,
            y,
            color,
        ),
        'w' => paint_path(
            canvas,
            "M1,0 h2 v3 h1 v-1 h1 v1 h1 v-3 h2 v7 h-2 v-1 h-1 v-1 h-1 v1 h-1 v1 h-2 v-7",
            x,
            y,
            color,
        ),
        'x' => paint_path(
            canvas,
            "M1,0 h2 v1 h1 v1 h1 v-1 h1 v-1 h2 v2 h-1 v1 h-1 v1 h1 v1 h1 v2 h-2 v-1 h-1 v-1 h-1 v1 h-1 v1 h-2 v-2 h1 v-1 h1 v-1 h-1 v-1 h-1 v-2",
            x,
            y,
            color,
        ),
        'y' => paint_path(
            canvas,
            "M2,0 h2 v3 h2 v-3 h2 v3 h-1 v1 h-1 v3 h-2 v-3 h-1 v-1 h-1 v-3",
            x,
            y,
            color,
        ),
        'z' => paint_path(
            canvas,
            "M1,0 h7 v2 h-1 v1 h-1 v1 h-1 v1 h-1 v1 h4 v1 h-7 v-2 h1 v-1 h1 v-1 h1 v-1 h1 v-1 h-4 v-1",
            x,
            y,
            color,
        ),
        '-' => canvas.rect(x + 1, y + 3, 6, 2, color),
        '+' => {
            canvas.rect(x + 1, y + 3, 6, 2, color);
            canvas.rect(x + 3, y + 1, 2, 6, color);
        }
        ':' => {
            canvas.rect(x + 2, y + 1, 2, 2, color);
            canvas.rect(x + 2, y + 5, 2, 2, color);
        }
        '.' => canvas.rect(x + 2, y + 5, 2, 2, color),
        '/' => paint_path(
            canvas,
            "M5,0 h2 v1 h-1 v1 h-1 v2 h-1 v1 h-1 v1 h-1 v1 h-2 v-1 h1 v-1 h1 v-1 h1 v-2 h1 v-1 h1 z",
            x,
            y,
            color,
        ),
        '?' => {
            paint_path(
                canvas,
                "M2,0 h5 v1 h1 v2 h-1 v1 h-1 v1 h-3 v-1 h2 v-1 h1 v-2 h-3 v2 h-2 v-2 h1 v-1",
                x,
                y,
                color,
            );
            canvas.rect(x + 3, y + 6, 3, 1, color);
        }
        '#' => {
            canvas.rect(x + 2, y, 1, 7, color);
            canvas.rect(x + 5, y, 1, 7, color);
            canvas.rect(x, y + 2, 8, 1, color);
            canvas.rect(x, y + 4, 8, 1, color);
        }
        'Ⅰ' => paint_path(
            canvas,
            "M2,0 h4 v1 h-1 v5 h1 v1 h-4 v-1 h1 v-5 h-1 v-1",
            x,
            y,
            color,
        ),
        'Ⅱ' => {
            canvas.rect(x + 2, y, 5, 1, color);
            canvas.rect(x + 3, y + 1, 1, 5, color);
            canvas.rect(x + 5, y + 1, 1, 5, color);
            canvas.rect(x + 2, y + 6, 5, 1, color);
        }
        '←' => paint_path(
            canvas,
            "M1,3 h1 v-1 h1 v-1 h1 v-1 h1 v2 h3 v3 h-3 v2 h-1 v-1 h-1 v-1 h-1 v-1 h-1 v-1",
            x,
            y,
            color,
        ),
        '↑' => canvas.path_with_transform(
            "M1,3 h1 v-1 h1 v-1 h1 v-1 h1 v2 h3 v3 h-3 v2 h-1 v-1 h-1 v-1 h-1 v-1 h-1 v-1",
            color,
            90.0,
            x + 8,
            y - 1,
        ),
        '→' => paint_path(
            canvas,
            "M1,2 h3 v-2 h1 v1 h1 v1 h1 v1 h1 v1 h-1 v1 h-1 v1 h-1 v1 h-1 v-2 h-3 v-3",
            x,
            y,
            color,
        ),
        '↓' => canvas.path_with_transform(
            "M1,2 h3 v-2 h1 v1 h1 v1 h1 v1 h1 v1 h-1 v1 h-1 v1 h-1 v1 h-1 v-2 h-3 v-3",
            color,
            90.0,
            x + 8,
            y - 1,
        ),
        '©' => {
            canvas.rect(x + 2, y, 4, 1, color);
            canvas.rect(x + 2, y + 7, 4, 1, color);
            canvas.rect(x, y + 2, 1, 4, color);
            canvas.rect(x + 7, y + 2, 1, 4, color);
            canvas.rect(x + 1, y + 1, 1, 1, color);
            canvas.rect(x + 6, y + 1, 1, 1, color);
            canvas.rect(x + 1, y + 6, 1, 1, color);
            canvas.rect(x + 6, y + 6, 1, 1, color);
            paint_path(canvas, "M3,2 h3 v1 h-3 v2 h3 v1 h-3 v-1 h-1 v-2 h1 v-1", x, y, color);
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "../../tests/unit/text.rs"]
mod tests;
