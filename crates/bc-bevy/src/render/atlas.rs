//! Procedural sprite atlas keyed by string.
//!
//! Every sprite is rasterized at startup at its native pixel size on a
//! transparent canvas and stored as a Bevy texture under a string key. No
//! external image is loaded: all sprites are procedural.

use std::collections::BTreeMap;
use std::fmt;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::draw::PixelCanvas;
use super::effects;
use super::tank;
use super::terrain;

/// One generated texture: its key and native size.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextureSpec {
    /// Atlas key.
    pub key: String,
    /// Native width in pixels.
    pub width: u32,
    /// Native height in pixels.
    pub height: u32,
}

/// Error returned when a key is not in the atlas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingTexture(pub String);

impl fmt::Display for MissingTexture {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "SpriteAtlas: texture not found for key \"{}\"",
            self.0
        )
    }
}

impl std::error::Error for MissingTexture {}

/// Registry of the procedurally generated textures.
#[derive(Debug, Default, Resource)]
pub struct SpriteAtlas {
    textures: BTreeMap<String, Handle<Image>>,
    canvases: BTreeMap<String, PixelCanvas>,
}

impl SpriteAtlas {
    /// Rasterizes every sprite of the catalog into `images`.
    pub fn build(images: &mut Assets<Image>) -> Self {
        let mut atlas = Self::default();
        for spec in catalog() {
            let mut canvas = PixelCanvas::new(spec.width, spec.height);
            draw_sprite(&mut canvas, &spec.key);
            let image = image_from_canvas(&canvas);
            atlas.textures.insert(spec.key.clone(), images.add(image));
            atlas.canvases.insert(spec.key, canvas);
        }
        bevy::log::debug!(textures = atlas.textures.len(), "sprite atlas built");
        atlas
    }

    /// Texture of a key.
    ///
    /// Fails fast on an unknown key so a sprite never renders silently blank.
    pub fn get(&self, key: &str) -> Result<Handle<Image>, MissingTexture> {
        self.textures
            .get(key)
            .cloned()
            .ok_or_else(|| MissingTexture(key.to_string()))
    }

    /// Whether the key is present, without failing.
    pub fn has(&self, key: &str) -> bool {
        self.textures.contains_key(key)
    }

    /// Rasterized pixels of a key, used when baking stage layers.
    pub fn canvas(&self, key: &str) -> Result<&PixelCanvas, MissingTexture> {
        self.canvases
            .get(key)
            .ok_or_else(|| MissingTexture(key.to_string()))
    }

    /// Builds an atlas from pre-rasterized canvases only, for tests.
    #[cfg(test)]
    pub(crate) fn from_canvases(canvases: BTreeMap<String, PixelCanvas>) -> Self {
        Self {
            textures: BTreeMap::new(),
            canvases,
        }
    }

    /// Number of textures.
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// Whether the atlas is empty.
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }
}

/// Uploads a canvas as a Bevy image.
pub fn image_from_canvas(canvas: &PixelCanvas) -> Image {
    Image::new(
        Extent3d {
            width: canvas.width(),
            height: canvas.height(),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        canvas.pixels().to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

/// Draws the art of one catalog key into its canvas.
fn draw_sprite(canvas: &mut PixelCanvas, key: &str) {
    if let Some(tank_key) = key.strip_prefix("tank/") {
        tank::draw_tank_key(canvas, tank_key);
        return;
    }
    match key {
        "brick/true" => terrain::draw_brick(canvas, true),
        "brick/false" => terrain::draw_brick(canvas, false),
        "steel" => terrain::draw_steel(canvas),
        "river/0" => terrain::draw_river(canvas, 0),
        "river/1" => terrain::draw_river(canvas, 1),
        "forest" => terrain::draw_forest(canvas),
        "snow" => terrain::draw_snow(canvas),
        "eagle/initial" => terrain::draw_eagle_initial(canvas),
        "eagle/broken" => terrain::draw_eagle_broken(canvas),
        "bullet" => effects::draw_bullet(canvas),
        "explosion/s0" => effects::draw_explosion(canvas, "s0"),
        "explosion/s1" => effects::draw_explosion(canvas, "s1"),
        "explosion/s2" => effects::draw_explosion(canvas, "s2"),
        "explosion/b0" => effects::draw_explosion(canvas, "b0"),
        "explosion/b1" => effects::draw_explosion(canvas, "b1"),
        "powerup/tank" => effects::draw_power_up(canvas, "tank"),
        "powerup/star" => effects::draw_power_up(canvas, "star"),
        "powerup/grenade" => effects::draw_power_up(canvas, "grenade"),
        "powerup/timer" => effects::draw_power_up(canvas, "timer"),
        "powerup/helmet" => effects::draw_power_up(canvas, "helmet"),
        "powerup/shovel" => effects::draw_power_up(canvas, "shovel"),
        "flicker/0" => effects::draw_flicker(canvas, 0),
        "flicker/1" => effects::draw_flicker(canvas, 1),
        "flicker/2" => effects::draw_flicker(canvas, 2),
        "flicker/3" => effects::draw_flicker(canvas, 3),
        "helmet/0" => effects::draw_helmet(canvas, 0),
        "helmet/1" => effects::draw_helmet(canvas, 1),
        "score/100" => effects::draw_score(canvas, 100),
        "score/200" => effects::draw_score(canvas, 200),
        "score/300" => effects::draw_score(canvas, 300),
        "score/400" => effects::draw_score(canvas, 400),
        "score/500" => effects::draw_score(canvas, 500),
        _ => {}
    }
}

/// The one atlas shared by the whole application.
#[derive(Debug, Resource)]
pub struct SharedAtlas(pub SpriteAtlas);

/// Builds the shared atlas once at startup.
pub(crate) fn build_shared_atlas(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(SharedAtlas(SpriteAtlas::build(&mut images)));
}

/// Every generated key with its native size, in registration order.
pub fn catalog() -> Vec<TextureSpec> {
    const TANK_SIDES: [&str; 2] = ["player", "bot"];
    const TANK_LEVELS: [&str; 4] = ["basic", "fast", "power", "armor"];
    const TANK_COLORS: [&str; 4] = ["yellow", "green", "silver", "red"];
    const POWER_UP_NAMES: [&str; 6] = ["tank", "star", "grenade", "timer", "helmet", "shovel"];
    const SCORES: [u32; 5] = [100, 200, 300, 400, 500];

    let mut specs = Vec::new();
    let mut push = |key: String, width: u32, height: u32| {
        specs.push(TextureSpec { key, width, height });
    };
    for shape in ["true", "false"] {
        push(format!("brick/{shape}"), 4, 4);
    }
    push(String::from("steel"), 8, 8);
    for frame in 0..2 {
        push(format!("river/{frame}"), 16, 16);
    }
    push(String::from("forest"), 16, 16);
    push(String::from("snow"), 16, 16);
    push(String::from("eagle/initial"), 16, 16);
    push(String::from("eagle/broken"), 16, 16);
    for side in TANK_SIDES {
        for level in TANK_LEVELS {
            for color in TANK_COLORS {
                for shape in 0..2 {
                    push(format!("tank/{side}/{level}/{color}/{shape}"), 16, 16);
                }
            }
        }
    }
    push(String::from("bullet"), 3, 3);
    for shape in ["s0", "s1", "s2"] {
        push(format!("explosion/{shape}"), 16, 16);
    }
    for shape in ["b0", "b1"] {
        push(format!("explosion/{shape}"), 32, 32);
    }
    for name in POWER_UP_NAMES {
        push(format!("powerup/{name}"), 16, 16);
    }
    for frame in 0..4 {
        push(format!("flicker/{frame}"), 16, 16);
    }
    for frame in 0..2 {
        push(format!("helmet/{frame}"), 16, 16);
    }
    for score in SCORES {
        push(format!("score/{score}"), 16, 16);
    }
    specs
}

#[cfg(test)]
#[path = "../../tests/unit/atlas.rs"]
mod tests;
