//! CPU bake of the stage layers from the sprite atlas.
//!
//! Each layer is painted into one 208x208 transparent canvas in the order the
//! original container uses, so the result is a single image per layer.

use bc_core::map::TerrainMap;

use super::atlas::{MissingTexture, SpriteAtlas};
use super::draw::PixelCanvas;

/// Side length of a baked layer in pixels.
pub const BAKE_SIZE: u32 = 208;

/// Brick shape of one 4x4 sub-cell: alternating by row and column.
pub fn brick_shape(row: usize, col: usize) -> bool {
    (row + col).is_multiple_of(2)
}

/// Bakes steel, brick and snow into one terrain layer.
///
/// Paint order is steel, then brick, then snow, so snow overrides where the
/// layers overlap.
pub fn bake_terrain(
    terrain: &TerrainMap,
    atlas: &SpriteAtlas,
) -> Result<PixelCanvas, MissingTexture> {
    let mut canvas = PixelCanvas::new(BAKE_SIZE, BAKE_SIZE);
    let mut steel = Vec::new();
    terrain.for_each_steel(|x, y, _| steel.push((x, y)));
    for (x, y) in &steel {
        canvas.blit(atlas.canvas("steel")?, *x as i32, *y as i32);
    }
    let mut bricks = Vec::new();
    terrain.for_each_brick(|x, y, _| bricks.push((x, y)));
    for (x, y) in &bricks {
        let key = if brick_shape((*y / 4.0) as usize, (*x / 4.0) as usize) {
            "brick/true"
        } else {
            "brick/false"
        };
        canvas.blit(atlas.canvas(key)?, *x as i32, *y as i32);
    }
    let mut snow = Vec::new();
    terrain.for_each_snow(|x, y, _| snow.push((x, y)));
    for (x, y) in &snow {
        canvas.blit(atlas.canvas("snow")?, *x as i32, *y as i32);
    }
    bevy::log::debug!(
        steel = steel.len(),
        bricks = bricks.len(),
        snow = snow.len(),
        "terrain baked"
    );
    Ok(canvas)
}

/// Bakes the forest overlay.
pub fn bake_forest(
    terrain: &TerrainMap,
    atlas: &SpriteAtlas,
) -> Result<PixelCanvas, MissingTexture> {
    let mut canvas = PixelCanvas::new(BAKE_SIZE, BAKE_SIZE);
    let mut cells = Vec::new();
    terrain.for_each_forest(|x, y, _| cells.push((x, y)));
    for (x, y) in &cells {
        canvas.blit(atlas.canvas("forest")?, *x as i32, *y as i32);
    }
    bevy::log::debug!(forest = cells.len(), "forest baked");
    Ok(canvas)
}

/// Bakes one river animation frame.
pub fn bake_river(
    terrain: &TerrainMap,
    atlas: &SpriteAtlas,
    shape: usize,
) -> Result<PixelCanvas, MissingTexture> {
    let key = format!("river/{shape}");
    let mut canvas = PixelCanvas::new(BAKE_SIZE, BAKE_SIZE);
    let mut cells = Vec::new();
    terrain.for_each_river(|x, y, _| cells.push((x, y)));
    for (x, y) in &cells {
        canvas.blit(atlas.canvas(&key)?, *x as i32, *y as i32);
    }
    bevy::log::debug!(river = cells.len(), shape, "river baked");
    Ok(canvas)
}

#[cfg(test)]
#[path = "../../tests/unit/bake.rs"]
mod tests;
