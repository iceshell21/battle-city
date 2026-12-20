//! Stage preview images composed from the terrain sprites.
//!
//! The preview is a 208x208 image: a black background, the ground layer
//! (river, steel, brick, snow, eagle) and the forest layer on top. It reuses
//! the same atlas sprites as the battlefield bake, so a stage thumbnail looks
//! exactly like the battlefield terrain.

use bc_core::map::TerrainMap;
use bevy::prelude::*;

use super::atlas::{MissingTexture, SpriteAtlas};
use super::bake::{bake_forest, bake_terrain, BAKE_SIZE};
use super::draw::PixelCanvas;

/// Ground and forest layers of a stage preview, transparent where empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainLayers {
    /// Everything below tanks: river, steel, brick, snow and the eagle.
    pub ground: PixelCanvas,
    /// Forest overlay drawn above tanks.
    pub forest: PixelCanvas,
}

impl TerrainLayers {
    /// Composes the layers over a black background into the preview image.
    pub fn compose(&self) -> PixelCanvas {
        let mut canvas = PixelCanvas::new(BAKE_SIZE, BAKE_SIZE);
        canvas.rect(0, 0, BAKE_SIZE, BAKE_SIZE, Color::BLACK);
        canvas.blit(&self.ground, 0, 0);
        canvas.blit(&self.forest, 0, 0);
        canvas
    }
}

/// Paints the ground and forest layers of a stage preview.
///
/// Ground order is river frame 0, steel, brick, snow and finally the eagle.
/// The identity cache of the original is adapter-specific and left to the
/// caller, which knows the stage identity.
pub fn render_terrain_layers(
    terrain: &TerrainMap,
    atlas: &SpriteAtlas,
) -> Result<TerrainLayers, MissingTexture> {
    let mut ground = PixelCanvas::new(BAKE_SIZE, BAKE_SIZE);
    let mut river = Vec::new();
    terrain.for_each_river(|x, y, _| river.push((x, y)));
    for (x, y) in &river {
        ground.blit(atlas.canvas("river/0")?, *x as i32, *y as i32);
    }
    ground.blit(&bake_terrain(terrain, atlas)?, 0, 0);
    if let Some(eagle) = terrain.eagle() {
        ground.blit(
            atlas.canvas("eagle/initial")?,
            eagle.x as i32,
            eagle.y as i32,
        );
    }
    let forest = bake_forest(terrain, atlas)?;
    bevy::log::debug!(
        river = river.len(),
        eagle = terrain.eagle().is_some(),
        "preview layers painted"
    );
    Ok(TerrainLayers { ground, forest })
}

/// Renders the full 208x208 stage preview image.
pub fn render_stage_preview(
    terrain: &TerrainMap,
    atlas: &SpriteAtlas,
) -> Result<PixelCanvas, MissingTexture> {
    let preview = render_terrain_layers(terrain, atlas)?.compose();
    bevy::log::debug!("stage preview rendered");
    Ok(preview)
}

#[cfg(test)]
#[path = "../../tests/unit/preview.rs"]
mod tests;
