//! Pixel drawing primitives for procedural sprites.
//!
//! Sprites are painted on a transparent [`PixelCanvas`] with the primitives
//! `rect`, `pixel`, `path` and `bitmap`, then uploaded as textures by the
//! atlas.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use bevy::prelude::*;

/// Character grid scheme: every character maps to the color it paints.
///
/// A character missing from the map is transparent; callers leave the
/// transparent characters (spaces, `none`) out.
pub type ColorScheme = BTreeMap<char, Color>;

/// RGBA8 pixel buffer of one sprite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixelCanvas {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl PixelCanvas {
    /// Creates a fully transparent canvas.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; (width * height * 4) as usize],
        }
    }

    /// Canvas width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Canvas height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Raw RGBA8 pixels in row-major order.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Paints one pixel; out-of-canvas coordinates are dropped.
    fn set(&mut self, x: i32, y: i32, color: Srgba) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let index = ((y as u32 * self.width + x as u32) * 4) as usize;
        self.pixels[index..index + 4].copy_from_slice(&color.to_u8_array());
    }

    /// Fills a rectangle.
    pub fn rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color) {
        let color = color.to_srgba();
        for dy in 0..h as i32 {
            for dx in 0..w as i32 {
                self.set(x + dx, y + dy, color);
            }
        }
    }

    /// Paints a single pixel.
    pub fn pixel(&mut self, x: i32, y: i32, color: Color) {
        self.set(x, y, color.to_srgba());
    }

    /// Fills an SVG path of straight segments (`M`, `L`, `H`, `V`, `Z`, both
    /// absolute and relative).
    ///
    /// Curves are not part of the built-in sprite art and are ignored.
    pub fn path(&mut self, d: &str, color: Color) {
        for polygon in parse_path(d) {
            self.fill_polygon(&polygon, color.to_srgba());
        }
    }

    /// Stamps a character grid: each mapped character paints one pixel at
    /// `(ox + dx, oy + dy)`.
    pub fn bitmap(&mut self, d: &[&str], scheme: &ColorScheme, ox: i32, oy: i32) {
        for (dy, row) in d.iter().enumerate() {
            for (dx, character) in row.chars().enumerate() {
                if let Some(color) = scheme.get(&character) {
                    self.set(ox + dx as i32, oy + dy as i32, color.to_srgba());
                }
            }
        }
    }

    /// Copies another canvas downsampled by an integer factor, nearest
    /// neighbour, source-over.
    pub fn blit_scaled(&mut self, source: &PixelCanvas, ox: i32, oy: i32, divisor: u32) {
        if divisor == 0 {
            return;
        }
        for y in 0..source.height / divisor {
            for x in 0..source.width / divisor {
                let pixel = source.pixel_at(x * divisor, y * divisor);
                if pixel[3] == 0 {
                    continue;
                }
                self.blend(ox + x as i32, oy + y as i32, pixel);
            }
        }
    }

    /// Copies a rectangle of another canvas over this one at an offset,
    /// source-over. The region is `(x, y, width, height)` in source space.
    pub fn blit_region(
        &mut self,
        source: &PixelCanvas,
        ox: i32,
        oy: i32,
        region: (u32, u32, u32, u32),
    ) {
        let (rx, ry, width, height) = region;
        for y in ry..ry.saturating_add(height).min(source.height) {
            for x in rx..rx.saturating_add(width).min(source.width) {
                let pixel = source.pixel_at(x, y);
                if pixel[3] == 0 {
                    continue;
                }
                self.blend(ox + (x - rx) as i32, oy + (y - ry) as i32, pixel);
            }
        }
    }

    /// Copies another canvas nearest-upscaled by an integer factor,
    /// source-over.
    pub fn blit_upscaled(&mut self, source: &PixelCanvas, ox: i32, oy: i32, factor: u32) {
        if factor == 0 {
            return;
        }
        for y in 0..source.height {
            for x in 0..source.width {
                let pixel = source.pixel_at(x, y);
                if pixel[3] == 0 {
                    continue;
                }
                for dy in 0..factor {
                    for dx in 0..factor {
                        self.blend(
                            ox + (x * factor + dx) as i32,
                            oy + (y * factor + dy) as i32,
                            pixel,
                        );
                    }
                }
            }
        }
    }

    /// Copies another canvas rotated by whole quarter turns clockwise
    /// (requires a square source), source-over.
    pub fn blit_rotated(&mut self, source: &PixelCanvas, ox: i32, oy: i32, turns: u32) {
        if source.width != source.height {
            return;
        }
        let size = source.width;
        for y in 0..size {
            for x in 0..size {
                let pixel = source.pixel_at(x, y);
                if pixel[3] == 0 {
                    continue;
                }
                let (dx, dy) = match turns % 4 {
                    0 => (x, y),
                    1 => (size - 1 - y, x),
                    2 => (size - 1 - x, size - 1 - y),
                    _ => (y, size - 1 - x),
                };
                self.blend(ox + dx as i32, oy + dy as i32, pixel);
            }
        }
    }

    /// Copies another canvas over this one at an offset with a uniform
    /// opacity multiplier, source-over.
    pub fn blit_with_opacity(&mut self, source: &PixelCanvas, ox: i32, oy: i32, opacity: f32) {
        let opacity = opacity.clamp(0.0, 1.0);
        for y in 0..source.height {
            for x in 0..source.width {
                let mut pixel = source.pixel_at(x, y);
                if pixel[3] == 0 {
                    continue;
                }
                pixel[3] = (f32::from(pixel[3]) * opacity).round() as u8;
                if pixel[3] == 0 {
                    continue;
                }
                self.blend(ox + x as i32, oy + y as i32, pixel);
            }
        }
    }

    /// Copies another canvas nearest-resampled by an arbitrary positive
    /// scale, source-over.
    pub fn blit_resampled(&mut self, source: &PixelCanvas, ox: i32, oy: i32, scale: f64) {
        if scale <= 0.0 {
            return;
        }
        let width = (f64::from(source.width) * scale).round().max(1.0) as u32;
        let height = (f64::from(source.height) * scale).round().max(1.0) as u32;
        for y in 0..height {
            let sy = (f64::from(y) / scale).floor() as u32;
            if sy >= source.height {
                continue;
            }
            for x in 0..width {
                let sx = (f64::from(x) / scale).floor() as u32;
                if sx >= source.width {
                    continue;
                }
                let pixel = source.pixel_at(sx, sy);
                if pixel[3] == 0 {
                    continue;
                }
                self.blend(ox + x as i32, oy + y as i32, pixel);
            }
        }
    }

    /// Copies another canvas over this one at an offset, source-over.
    pub fn blit(&mut self, source: &PixelCanvas, ox: i32, oy: i32) {
        for y in 0..source.height {
            for x in 0..source.width {
                let pixel = source.pixel_at(x, y);
                if pixel[3] == 0 {
                    continue;
                }
                self.blend(ox + x as i32, oy + y as i32, pixel);
            }
        }
    }

    /// Reads one pixel; out-of-canvas coordinates are transparent.
    pub fn pixel_at(&self, x: u32, y: u32) -> [u8; 4] {
        if x >= self.width || y >= self.height {
            return [0; 4];
        }
        let index = ((y * self.width + x) * 4) as usize;
        let mut pixel = [0; 4];
        pixel.copy_from_slice(&self.pixels[index..index + 4]);
        pixel
    }

    /// Composites one RGBA8 source pixel over the canvas.
    fn blend(&mut self, x: i32, y: i32, source: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let index = ((y as u32 * self.width + x as u32) * 4) as usize;
        let mut destination = [0; 4];
        destination.copy_from_slice(&self.pixels[index..index + 4]);
        let sa = f32::from(source[3]) / 255.0;
        let da = f32::from(destination[3]) / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0 {
            return;
        }
        let mut out = [0; 4];
        for channel in 0..3 {
            let value = (f32::from(source[channel]) * sa
                + f32::from(destination[channel]) * da * (1.0 - sa))
                / out_a;
            out[channel] = value.round().clamp(0.0, 255.0) as u8;
        }
        out[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        self.pixels[index..index + 4].copy_from_slice(&out);
    }

    /// Fills an SVG path after rotating it by `degrees` (clockwise on screen)
    /// around the origin and translating it by `(dx, dy)`.
    pub fn path_with_transform(&mut self, d: &str, color: Color, degrees: f64, dx: i32, dy: i32) {
        let radians = degrees.to_radians();
        let (sin, cos) = radians.sin_cos();
        for polygon in parse_path(d) {
            let transformed: Vec<(f64, f64)> = polygon
                .into_iter()
                .map(|(x, y)| {
                    (
                        x * cos - y * sin + f64::from(dx),
                        x * sin + y * cos + f64::from(dy),
                    )
                })
                .collect();
            self.fill_polygon(&transformed, color.to_srgba());
        }
    }

    /// Fills a polygon with the even-odd rule.
    fn fill_polygon(&mut self, points: &[(f64, f64)], color: Srgba) {
        if points.len() < 3 {
            return;
        }
        let min_y = points
            .iter()
            .map(|point| point.1)
            .fold(f64::INFINITY, f64::min)
            .floor()
            .max(0.0) as i32;
        let max_y = points
            .iter()
            .map(|point| point.1)
            .fold(f64::NEG_INFINITY, f64::max)
            .ceil() as i32;
        for y in min_y..max_y {
            let scan = f64::from(y) + 0.5;
            let mut crossings = Vec::new();
            for index in 0..points.len() {
                let (x1, y1) = points[index];
                let (x2, y2) = points[(index + 1) % points.len()];
                if (y1 <= scan) != (y2 <= scan) {
                    crossings.push(x1 + (scan - y1) * (x2 - x1) / (y2 - y1));
                }
            }
            crossings.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
            for pair in crossings.chunks(2) {
                let [start, end] = pair else {
                    break;
                };
                for x in start.round() as i32..end.round() as i32 {
                    self.set(x, y, color);
                }
            }
        }
    }
}

/// One SVG path command with its numbers.
#[derive(Debug, Clone, PartialEq)]
struct PathCommand {
    letter: char,
    values: Vec<f64>,
}

/// Splits a path string into commands and numbers.
fn path_commands(d: &str) -> Vec<PathCommand> {
    let mut commands: Vec<PathCommand> = Vec::new();
    let mut number = String::new();
    let flush = |commands: &mut Vec<PathCommand>, number: &mut String| {
        if let Ok(value) = number.parse::<f64>() {
            if let Some(command) = commands.last_mut() {
                command.values.push(value);
            }
        }
        number.clear();
    };
    for character in d.chars() {
        if character.is_ascii_alphabetic() {
            flush(&mut commands, &mut number);
            commands.push(PathCommand {
                letter: character,
                values: Vec::new(),
            });
        } else if character.is_ascii_digit()
            || character == '.'
            || character == '-'
            || character == '+'
        {
            number.push(character);
        } else if character.is_whitespace() || character == ',' {
            flush(&mut commands, &mut number);
        }
    }
    flush(&mut commands, &mut number);
    commands
}

/// Parses a path of straight segments into polygons.
fn parse_path(d: &str) -> Vec<Vec<(f64, f64)>> {
    let mut polygons = Vec::new();
    let mut current: Vec<(f64, f64)> = Vec::new();
    let mut position = (0.0, 0.0);
    let mut start = (0.0, 0.0);
    for command in path_commands(d) {
        let relative = command.letter.is_ascii_lowercase();
        let mut values = command.values.iter().copied().peekable();
        match command.letter {
            'M' | 'm' => {
                while let (Some(x), Some(y)) = (values.next(), values.next()) {
                    let point = if relative {
                        (position.0 + x, position.1 + y)
                    } else {
                        (x, y)
                    };
                    if !current.is_empty() {
                        polygons.push(std::mem::take(&mut current));
                    }
                    current.push(point);
                    position = point;
                    start = point;
                }
            }
            'L' | 'l' => {
                while let (Some(x), Some(y)) = (values.next(), values.next()) {
                    let point = if relative {
                        (position.0 + x, position.1 + y)
                    } else {
                        (x, y)
                    };
                    current.push(point);
                    position = point;
                }
            }
            'H' | 'h' => {
                for x in values {
                    let point = if relative {
                        (position.0 + x, position.1)
                    } else {
                        (x, position.1)
                    };
                    current.push(point);
                    position = point;
                }
            }
            'V' | 'v' => {
                for y in values {
                    let point = if relative {
                        (position.0, position.1 + y)
                    } else {
                        (position.0, y)
                    };
                    current.push(point);
                    position = point;
                }
            }
            'Z' | 'z' => {
                if !current.is_empty() {
                    polygons.push(std::mem::take(&mut current));
                }
                position = start;
            }
            _ => {}
        }
    }
    if !current.is_empty() {
        polygons.push(current);
    }
    polygons
}

#[cfg(test)]
#[path = "../../tests/unit/draw.rs"]
mod tests;
