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
use super::ui::CanvasCache;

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

/// Black 208x208 thumbnail used when a stage is missing or fails to paint.
fn black_preview() -> PixelCanvas {
    let mut canvas = PixelCanvas::new(BAKE_SIZE, BAKE_SIZE);
    canvas.rect(0, 0, BAKE_SIZE, BAKE_SIZE, Color::BLACK);
    canvas
}

/// A stage thumbnail to draw: its cache identity, the stage and the sprite
/// source.
#[derive(Debug, Clone, Copy)]
pub struct StageThumbnail<'a> {
    /// Cache identity of the stage.
    pub id: &'a str,
    /// Stage terrain, or `None` for the black placeholder.
    pub stage: Option<&'a TerrainMap>,
    /// Sprite source of the preview.
    pub atlas: &'a SpriteAtlas,
}

impl StageThumbnail<'_> {
    /// Draws the thumbnail at `(x, y)` scaled by `scale`.
    ///
    /// A missing stage paints a black square. A painted preview is cached by
    /// `id`, so the same stage is never repainted; a paint failure is logged
    /// and cached as black so a broken stage does not retry every frame.
    pub fn draw(
        &self,
        canvas: &mut PixelCanvas,
        cache: &mut CanvasCache,
        x: i32,
        y: i32,
        scale: f64,
    ) {
        let Some(terrain) = self.stage else {
            canvas.blit_resampled(&black_preview(), x, y, scale);
            return;
        };
        let thumbnail = cache.get_or_paint(self.id, || {
            match render_stage_preview(terrain, self.atlas) {
                Ok(preview) => preview,
                Err(error) => {
                    bevy::log::error!(%error, "stage preview failed");
                    black_preview()
                }
            }
        });
        canvas.blit_resampled(thumbnail, x, y, scale);
        bevy::log::debug!(id = self.id, scale, "stage thumbnail drawn");
    }
}

#[cfg(test)]
#[path = "../../tests/unit/preview.rs"]
mod tests;
