//! Render foundation: logical screen, backgrounds and layer stack.
//!
//! The whole presentation is laid out in a 256x240 logical space and shown at
//! 2x, exactly like a root container with `scale = 2`: every logical pixel
//! covers a 2x2 device-pixel square. The battlefield sits at logical (16,16)
//! inside that space.
//!
//! Bevy's world is Y-up while the logical canvas is Y-down. The scaled root is
//! placed at `(-128z, -120z)` for a zoom `z`, so the whole logical screen
//! `[0,256]x[0,240]` is centered in the window. The root's local space is Y-up
//! like the world: screen-level sprites are full-screen canvases centered at
//! `(128, 120)`, and the battlefield container sits at the field's top-left
//! corner `(16, 224)` with every Y inside it negated, which turns the core's
//! Y-down coordinates back into screen positions. The root follows the window
//! size, so the picture scales with the window.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

pub mod atlas;
pub mod bake;
pub mod draw;
pub mod effects;
pub mod hud;
pub mod preview;
pub mod stage;
pub mod tank;
pub mod terrain;
pub mod text;
pub mod ui;

/// Width of the logical screen in pixels.
pub const SCREEN_WIDTH: f32 = 256.0;
/// Height of the logical screen in pixels.
pub const SCREEN_HEIGHT: f32 = 240.0;
/// Display zoom: one logical pixel is a 2x2 device-pixel square.
pub const ZOOM_LEVEL: f32 = 2.0;
/// Width of the presentation window in device pixels.
pub const WINDOW_WIDTH: u32 = 512;
/// Height of the presentation window in device pixels.
pub const WINDOW_HEIGHT: u32 = 480;
/// Side length of the battlefield in pixels.
pub const FIELD_SIZE: f32 = 208.0;
/// Logical top-left corner of the battlefield.
pub const FIELD_ORIGIN: Vec2 = Vec2::new(16.0, 16.0);
/// NES-style gray frame color.
pub const SCREEN_COLOR: Color = Color::srgb(117.0 / 255.0, 117.0 / 255.0, 117.0 / 255.0);
/// Battlefield backdrop color.
pub const FIELD_COLOR: Color = Color::BLACK;
/// Title of the presentation window.
pub const WINDOW_TITLE: &str = "Battle City";
/// Z of the gray screen background.
const SCREEN_Z: f32 = -10.0;
/// Z of the black battlefield background.
const FIELD_Z: f32 = -1.0;

/// Draw layers of the battlefield, bottom to top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    /// Water animation.
    River,
    /// Brick, steel and snow, plus the eagle.
    Terrain,
    /// Bullets.
    Bullet,
    /// Tanks.
    Tank,
    /// Temporary shield around a tank.
    Helmet,
    /// Trees drawn over everything below them.
    Forest,
    /// Power-ups on the field.
    PowerUp,
    /// Explosions.
    Explosion,
    /// Spawn star.
    Flicker,
    /// Score popups, topmost.
    Score,
}

impl Layer {
    /// All layers in bottom-to-top order.
    pub const ALL: [Self; 10] = [
        Self::River,
        Self::Terrain,
        Self::Bullet,
        Self::Tank,
        Self::Helmet,
        Self::Forest,
        Self::PowerUp,
        Self::Explosion,
        Self::Flicker,
        Self::Score,
    ];

    /// Z index of this layer.
    pub fn z(self) -> f32 {
        match self {
            Self::River => 0.0,
            Self::Terrain => 1.0,
            Self::Bullet => 2.0,
            Self::Tank => 3.0,
            Self::Helmet => 4.0,
            Self::Forest => 5.0,
            Self::PowerUp => 6.0,
            Self::Explosion => 7.0,
            Self::Flicker => 8.0,
            Self::Score => 9.0,
        }
    }
}

/// Marker of the scaled root of the presentation.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderRoot;

/// Marker of the battlefield container at the logical field origin.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battlefield;

/// Marker of the gray screen background.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenBackground;

/// Marker of the black battlefield background.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattlefieldBackground;

/// Draw layer an entity belongs to.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerEntity(pub Layer);

/// Sets of the render schedule.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderSet {
    /// Mounts a stage whose generation changed, before any sync.
    Mount,
    /// Per-frame synchronization of the state mirror into the rendered
    /// entities, after the fixed update of this frame.
    Sync,
}

/// Presentation foundation: camera, scaled root, backgrounds and layers.
#[derive(Debug, Clone, Copy, Default)]
pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<stage::StageView>()
            .init_resource::<stage::StageRender>()
            .init_resource::<stage::SpritePools>()
            .init_resource::<hud::HudView>()
            .init_resource::<hud::HudRender>()
            .configure_sets(Update, (RenderSet::Mount, RenderSet::Sync).chain())
            .add_systems(Startup, (spawn_render_root, atlas::build_shared_atlas))
            .add_systems(
                Update,
                (fit_render_root, stage::mount_stage.in_set(RenderSet::Mount)),
            )
            .add_systems(
                Update,
                (
                    stage::sync_stage,
                    stage::sync_entities,
                    hud::sync_hud,
                    sync_render,
                )
                    .chain()
                    .in_set(RenderSet::Sync),
            )
            .add_systems(Last, stage::teardown_stage);
    }
}

/// Transform of the scaled root for a window size.
///
/// The 256x240 logical screen is scaled uniformly to fit the window and
/// centered. The local space is Y-up like the world, so the translation is
/// negative on both axes.
pub fn root_transform(width: f32, height: f32) -> Transform {
    let zoom = if width > 0.0 && height > 0.0 {
        (width / SCREEN_WIDTH).min(height / SCREEN_HEIGHT)
    } else {
        ZOOM_LEVEL
    };
    Transform::from_xyz(-SCREEN_WIDTH * zoom / 2.0, -SCREEN_HEIGHT * zoom / 2.0, 0.0)
        .with_scale(Vec3::splat(zoom))
}

/// Fits the logical screen into the window whenever its size changes.
fn fit_render_root(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut roots: Query<&mut Transform, With<RenderRoot>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Ok(mut transform) = roots.single_mut() else {
        return;
    };
    let next = root_transform(window.width(), window.height());
    if *transform != next {
        *transform = next;
        bevy::log::debug!(
            width = window.width(),
            height = window.height(),
            zoom = next.scale.x,
            "render root fitted to the window"
        );
    }
}

/// Spawns the camera and the logical screen hierarchy.
fn spawn_render_root(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands
        .spawn((
            RenderRoot,
            root_transform(WINDOW_WIDTH as f32, WINDOW_HEIGHT as f32),
            Visibility::default(),
        ))
        .with_children(|root| {
            root.spawn((
                ScreenBackground,
                Sprite::from_color(SCREEN_COLOR, Vec2::new(SCREEN_WIDTH, SCREEN_HEIGHT)),
                Transform::from_xyz(SCREEN_WIDTH / 2.0, SCREEN_HEIGHT / 2.0, SCREEN_Z),
            ));
            root.spawn((
                Battlefield,
                Transform::from_xyz(FIELD_ORIGIN.x, SCREEN_HEIGHT - FIELD_ORIGIN.y, 0.0),
                Visibility::default(),
            ))
            .with_children(|battlefield| {
                battlefield.spawn((
                    BattlefieldBackground,
                    Sprite::from_color(FIELD_COLOR, Vec2::splat(FIELD_SIZE)),
                    Transform::from_xyz(FIELD_SIZE / 2.0, -FIELD_SIZE / 2.0, FIELD_Z),
                ));
                for layer in Layer::ALL {
                    battlefield.spawn((
                        LayerEntity(layer),
                        Transform::from_xyz(0.0, 0.0, layer.z()),
                        Visibility::default(),
                    ));
                }
            });
            hud::spawn_hud(root);
        });
}

/// Synchronizes the rendered entities with the game state.
///
/// Rendering itself is explicit: there is no ticker, the fixed update runs
/// the simulation and this one ordered pass mirrors its result. Bevy draws the
/// world once per frame in its render schedule.
fn sync_render() {}

#[cfg(test)]
#[path = "../../tests/unit/render.rs"]
mod tests;
