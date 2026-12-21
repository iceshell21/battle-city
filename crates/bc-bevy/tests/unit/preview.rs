use super::*;
use std::collections::BTreeMap;

use bc_core::map::stage::parse_stage_map;
use bevy::color::ColorToPacked;

const STEEL: Color = Color::srgb(0.0, 0.0, 1.0);
const BRICK_TRUE: Color = Color::srgb(1.0, 0.0, 0.0);
const BRICK_FALSE: Color = Color::srgb(0.0, 1.0, 0.0);
const SNOW: Color = Color::srgb(1.0, 1.0, 1.0);
const FOREST: Color = Color::srgb(0.0, 0.5, 0.0);
const RIVER: Color = Color::srgb(0.0, 1.0, 1.0);
const EAGLE: Color = Color::srgb(0.5, 0.1, 0.1);

fn solid(width: u32, height: u32, color: Color) -> PixelCanvas {
    let mut canvas = PixelCanvas::new(width, height);
    canvas.rect(0, 0, width, height, color);
    canvas
}

fn atlas() -> SpriteAtlas {
    let mut canvases = BTreeMap::new();
    canvases.insert(String::from("steel"), solid(8, 8, STEEL));
    canvases.insert(String::from("brick/true"), solid(4, 4, BRICK_TRUE));
    canvases.insert(String::from("brick/false"), solid(4, 4, BRICK_FALSE));
    canvases.insert(String::from("snow"), solid(16, 16, SNOW));
    canvases.insert(String::from("forest"), solid(16, 16, FOREST));
    canvases.insert(String::from("river/0"), solid(16, 16, RIVER));
    canvases.insert(String::from("eagle/initial"), solid(16, 16, EAGLE));
    SpriteAtlas::from_canvases(canvases)
}

fn terrain_with(entries: &[(usize, usize, &str)]) -> TerrainMap {
    let mut rows: Vec<Vec<&str>> = vec![vec!["x"; 13]; 13];
    for (row, col, token) in entries {
        rows[*row][*col] = token;
    }
    let rows: Vec<String> = rows.iter().map(|items| items.join(" ")).collect();
    parse_stage_map(&rows).expect("map parses")
}

fn pixel_at(canvas: &PixelCanvas, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * canvas.width() + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&canvas.pixels()[index..index + 4]);
    pixel
}

fn rgba(color: Color) -> [u8; 4] {
    color.to_srgba().to_u8_array()
}

#[test]
fn test_ground_paints_river() {
    let terrain = terrain_with(&[(0, 0, "r")]);
    let layers = render_terrain_layers(&terrain, &atlas()).expect("layers");
    assert_eq!(pixel_at(&layers.ground, 0, 0), rgba(RIVER));
    assert_eq!(pixel_at(&layers.ground, 16, 0), [0, 0, 0, 0]);
}

#[test]
fn test_ground_paints_eagle() {
    let terrain = terrain_with(&[(6, 12, "e")]);
    let layers = render_terrain_layers(&terrain, &atlas()).expect("layers");
    assert_eq!(pixel_at(&layers.ground, 192, 96), rgba(EAGLE));
    assert_eq!(pixel_at(&layers.forest, 192, 96), [0, 0, 0, 0]);
}

#[test]
fn test_empty_map_has_no_eagle() {
    let terrain = terrain_with(&[]);
    let layers = render_terrain_layers(&terrain, &atlas()).expect("layers");
    assert_eq!(pixel_at(&layers.ground, 192, 96), [0, 0, 0, 0]);
}

#[test]
fn test_layers_split_ground_and_forest() {
    let terrain = terrain_with(&[(2, 3, "f"), (0, 0, "tf")]);
    let layers = render_terrain_layers(&terrain, &atlas()).expect("layers");
    assert_eq!(pixel_at(&layers.forest, 48, 32), rgba(FOREST));
    assert_eq!(pixel_at(&layers.ground, 48, 32), [0, 0, 0, 0]);
    assert_eq!(pixel_at(&layers.ground, 0, 0), rgba(STEEL));
    assert_eq!(pixel_at(&layers.forest, 0, 0), [0, 0, 0, 0]);
}

#[test]
fn test_stage_thumbnail_missing_stage_is_black() {
    let atlas = SpriteAtlas::default();
    let mut cache = CanvasCache::default();
    let mut canvas = PixelCanvas::new(224, 224);
    StageThumbnail {
        id: "none",
        stage: None,
        atlas: &atlas,
    }
    .draw(&mut canvas, &mut cache, 4, 8, 1.0);
    assert_eq!(pixel_at(&canvas, 4, 8), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 3, 8), [0, 0, 0, 0]);
    assert_eq!(pixel_at(&canvas, 4 + 207, 8 + 207), [0, 0, 0, 255]);
    assert!(cache.is_empty(), "a missing stage is not cached");
}

#[test]
fn test_stage_thumbnail_scales_and_caches() {
    let atlas = SpriteAtlas::default();
    let mut cache = CanvasCache::default();
    let terrain = TerrainMap::new();
    let mut canvas = PixelCanvas::new(128, 128);
    StageThumbnail {
        id: "stage/1",
        stage: Some(&terrain),
        atlas: &atlas,
    }
    .draw(&mut canvas, &mut cache, 0, 0, 0.5);
    assert!(cache.contains("stage/1"));
    assert_eq!(pixel_at(&canvas, 0, 0), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 103, 103), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 104, 0), [0, 0, 0, 0]);
}

#[test]
fn test_compose_starts_from_black_background() {
    let terrain = terrain_with(&[]);
    let preview = render_stage_preview(&terrain, &atlas()).expect("preview");
    assert_eq!(preview.width(), 208);
    assert_eq!(preview.height(), 208);
    assert!(preview
        .pixels()
        .chunks(4)
        .all(|pixel| pixel == [0, 0, 0, 255]));
}

#[test]
fn test_compose_stacks_forest_over_ground() {
    let layers = TerrainLayers {
        ground: solid(208, 208, RIVER),
        forest: solid(208, 208, FOREST),
    };
    let preview = layers.compose();
    assert_eq!(pixel_at(&preview, 0, 0), rgba(FOREST));
    assert_eq!(pixel_at(&preview, 100, 100), rgba(FOREST));
}

#[test]
fn test_compose_keeps_ground_where_forest_is_empty() {
    let layers = TerrainLayers {
        ground: solid(208, 208, RIVER),
        forest: PixelCanvas::new(208, 208),
    };
    let preview = layers.compose();
    assert_eq!(pixel_at(&preview, 0, 0), rgba(RIVER));
}

#[test]
fn test_fails_on_missing_atlas_key() {
    let terrain = terrain_with(&[(0, 0, "tf")]);
    let error = render_terrain_layers(&terrain, &SpriteAtlas::default()).expect_err("empty atlas");
    assert!(error.to_string().contains("steel"));
}
