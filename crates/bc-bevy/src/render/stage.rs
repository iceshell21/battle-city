//! Stage mount and terrain synchronization.
//!
//! The renderer mirrors one battle scene at a time. [`StageView`] carries the
//! current snapshot plus a generation that changes on every stage switch;
//! [`StageRender`] remembers what is currently mounted. The mount runs once
//! per generation, the sync runs every frame and handles the river animation,
//! the terrain re-bake after a version bump and the broken-eagle swap.

use std::collections::{BTreeMap, BTreeSet};

use bc_core::entities::flicker::FlickerShape;
use bc_core::entities::{Bullet, Flicker, PowerUp, ScorePopup};
use bc_core::map::TerrainMap;
use bc_core::types::PowerUpName;
use bevy::prelude::*;

use super::atlas::{image_from_canvas, SharedAtlas};
use super::bake::{bake_forest, bake_river, bake_terrain};
use super::{Layer, LayerEntity};

/// Period of the river animation in milliseconds.
pub const RIVER_PERIOD: f64 = 600.0;

/// Snapshot of the battle scene the renderer mirrors.
#[derive(Debug, Clone)]
pub struct StageSnapshot {
    /// Terrain of the current stage.
    pub map: TerrainMap,
    /// Simulation time in milliseconds.
    pub time: f64,
    /// Bullets in flight.
    pub bullets: Vec<Bullet>,
    /// Power-ups on the field.
    pub power_ups: Vec<PowerUp>,
    /// Spawn stars.
    pub flickers: Vec<Flicker>,
    /// Score popups.
    pub score_popups: Vec<ScorePopup>,
}

impl StageSnapshot {
    /// Empty snapshot of one stage.
    fn new(map: TerrainMap) -> Self {
        Self {
            map,
            time: 0.0,
            bullets: Vec::new(),
            power_ups: Vec::new(),
            flickers: Vec::new(),
            score_popups: Vec::new(),
        }
    }
}

/// Current scene snapshot plus the generation of the stage switch.
#[derive(Debug, Default, Resource)]
pub struct StageView {
    /// Changes on every stage switch; the renderer mounts when it differs.
    pub generation: u64,
    /// Current snapshot, if a stage is loaded.
    pub snapshot: Option<StageSnapshot>,
}

impl StageView {
    /// Replaces the snapshot with a new stage and bumps the generation.
    pub fn set_stage(&mut self, map: TerrainMap) {
        self.generation += 1;
        self.snapshot = Some(StageSnapshot::new(map));
    }

    /// Sets the simulation time without remounting.
    pub fn set_time(&mut self, time: f64) {
        if let Some(snapshot) = &mut self.snapshot {
            snapshot.time = time;
        }
    }

    /// Advances the simulation time without remounting.
    pub fn advance_time(&mut self, delta: f64) {
        if let Some(snapshot) = &mut self.snapshot {
            snapshot.time += delta;
        }
    }
}

/// Baked state of the mounted stage.
#[derive(Debug, Default, Resource)]
pub struct StageRender {
    mounted: Option<u64>,
    terrain_version: Option<u32>,
    terrain_sprite: Option<Entity>,
    eagle_sprite: Option<Entity>,
    eagle_broken: bool,
    river_sprite: Option<Entity>,
    river_frame: Option<usize>,
    river_handles: [Option<Handle<Image>>; 2],
}

/// Collects the layer entities in layer order.
fn layer_entities(layers: &Query<(Entity, &LayerEntity)>) -> Vec<(Layer, Entity)> {
    layers
        .iter()
        .map(|(entity, marker)| (marker.0, entity))
        .collect()
}

/// Looks up one layer entity.
fn find_layer(layers: &[(Layer, Entity)], layer: Layer) -> Option<Entity> {
    layers
        .iter()
        .find(|(candidate, _)| *candidate == layer)
        .map(|(_, entity)| *entity)
}

/// Mounts a new stage when its generation changed.
pub(crate) fn mount_stage(
    mut commands: Commands,
    view: Res<StageView>,
    mut state: ResMut<StageRender>,
    atlas: Res<SharedAtlas>,
    mut images: ResMut<Assets<Image>>,
    layers: Query<(Entity, &LayerEntity)>,
) {
    if state.mounted == Some(view.generation) {
        return;
    }
    let Some(snapshot) = &view.snapshot else {
        return;
    };
    let map = &snapshot.map;
    let terrain = match bake_terrain(map, &atlas.0) {
        Ok(canvas) => images.add(image_from_canvas(&canvas)),
        Err(error) => {
            bevy::log::error!(%error, "terrain bake failed");
            return;
        }
    };
    let mut river = [None, None];
    for (shape, slot) in river.iter_mut().enumerate() {
        match bake_river(map, &atlas.0, shape) {
            Ok(canvas) => *slot = Some(images.add(image_from_canvas(&canvas))),
            Err(error) => {
                bevy::log::error!(%error, "river bake failed");
                return;
            }
        }
    }
    let [Some(river_first), Some(river_second)] = river else {
        return;
    };
    let forest = match bake_forest(map, &atlas.0) {
        Ok(canvas) => images.add(image_from_canvas(&canvas)),
        Err(error) => {
            bevy::log::error!(%error, "forest bake failed");
            return;
        }
    };
    let eagle_initial = atlas.0.get("eagle/initial").ok();

    let layers = layer_entities(&layers);
    for (_, entity) in &layers {
        commands.entity(*entity).despawn_children();
    }

    let mut terrain_sprite = None;
    let mut eagle_sprite = None;
    if let Some(entity) = find_layer(&layers, Layer::Terrain) {
        commands.entity(entity).with_children(|parent| {
            terrain_sprite = Some(
                parent
                    .spawn((
                        Sprite::from_image(terrain),
                        Transform::from_xyz(104.0, 104.0, 0.0),
                    ))
                    .id(),
            );
            if let (Some(eagle), Some(handle)) = (map.eagle(), eagle_initial) {
                eagle_sprite = Some(
                    parent
                        .spawn((
                            Sprite::from_image(handle),
                            Transform::from_xyz(eagle.x as f32 + 8.0, eagle.y as f32 + 8.0, 1.0),
                        ))
                        .id(),
                );
            }
        });
    }
    if let Some(entity) = find_layer(&layers, Layer::Forest) {
        commands.entity(entity).with_children(|parent| {
            parent.spawn((
                Sprite::from_image(forest),
                Transform::from_xyz(104.0, 104.0, 0.0),
            ));
        });
    }
    let mut river_sprite = None;
    if let Some(entity) = find_layer(&layers, Layer::River) {
        commands.entity(entity).with_children(|parent| {
            river_sprite = Some(
                parent
                    .spawn((
                        Sprite::from_image(river_first.clone()),
                        Transform::from_xyz(104.0, 104.0, 0.0),
                    ))
                    .id(),
            );
        });
    }

    state.mounted = Some(view.generation);
    state.terrain_version = Some(map.version());
    state.terrain_sprite = terrain_sprite;
    state.eagle_sprite = eagle_sprite;
    state.eagle_broken = false;
    state.river_sprite = river_sprite;
    state.river_frame = Some(0);
    state.river_handles = [Some(river_first), Some(river_second)];
    bevy::log::debug!(
        generation = view.generation,
        eagle = eagle_sprite.is_some(),
        "stage mounted"
    );
}

/// Updates the river frame, re-bakes changed terrain and swaps the eagle.
pub(crate) fn sync_stage(
    view: Res<StageView>,
    mut state: ResMut<StageRender>,
    atlas: Res<SharedAtlas>,
    mut images: ResMut<Assets<Image>>,
    mut sprites: Query<&mut Sprite>,
) {
    let Some(snapshot) = &view.snapshot else {
        return;
    };
    if state.mounted != Some(view.generation) {
        return;
    }
    let map = &snapshot.map;
    if let Some(entity) = state.river_sprite {
        let frame = ((snapshot.time / RIVER_PERIOD).floor() as i64).rem_euclid(2) as usize;
        if state.river_frame != Some(frame) {
            if let (Ok(mut sprite), Some(handle)) =
                (sprites.get_mut(entity), state.river_handles[frame].clone())
            {
                sprite.image = handle;
                state.river_frame = Some(frame);
            }
        }
    }
    if state.terrain_version != Some(map.version()) {
        if let Some(entity) = state.terrain_sprite {
            match bake_terrain(map, &atlas.0) {
                Ok(canvas) => {
                    let handle = images.add(image_from_canvas(&canvas));
                    if let Ok(mut sprite) = sprites.get_mut(entity) {
                        sprite.image = handle;
                        state.terrain_version = Some(map.version());
                        bevy::log::debug!("terrain re-baked");
                    }
                }
                Err(error) => bevy::log::error!(%error, "terrain re-bake failed"),
            }
        }
    }
    if map.eagle_broken() && !state.eagle_broken {
        if let Some(entity) = state.eagle_sprite {
            if let Ok(handle) = atlas.0.get("eagle/broken") {
                if let Ok(mut sprite) = sprites.get_mut(entity) {
                    sprite.image = handle;
                    state.eagle_broken = true;
                    bevy::log::debug!("eagle marked broken");
                }
            }
        }
    }
}

/// Fills the view with the first built-in stage as a preview.
///
/// This is a bridge until the session owns the view.
pub fn preview_stage(mut view: ResMut<StageView>) {
    let Ok(registry) = bc_core::map::StageRegistry::builtin() else {
        return;
    };
    let Some(stage) = registry.get_stage_by_name("1") else {
        return;
    };
    let Ok(parsed) = bc_core::map::parse_stage(stage) else {
        return;
    };
    view.set_stage(parsed.terrain);
    bevy::log::info!("previewing stage 1");
}

/// Advances the preview clock from the application clock.
pub fn advance_preview_time(time: Res<Time>, mut view: ResMut<StageView>) {
    view.advance_time(time.delta_secs_f64() * 1000.0);
}

/// Sprite pools of the entity layers, keyed by entity id.
#[derive(Debug, Default, Resource)]
pub struct SpritePools {
    bullets: BTreeMap<u64, Entity>,
    power_ups: BTreeMap<u64, Entity>,
    flickers: BTreeMap<u64, Entity>,
    score_popups: BTreeMap<u64, Entity>,
}

/// Keeps one child sprite per id in a layer and despawns the stale ones.
fn reconcile(
    commands: &mut Commands,
    pool: &mut BTreeMap<u64, Entity>,
    ids: &[u64],
    layer: Entity,
    spawn: impl Fn(&mut Commands) -> Entity,
) {
    let seen: BTreeSet<u64> = ids.iter().copied().collect();
    for id in ids {
        if pool.contains_key(id) {
            continue;
        }
        let entity = spawn(commands);
        commands.entity(layer).add_child(entity);
        pool.insert(*id, entity);
    }
    let stale: Vec<u64> = pool
        .keys()
        .filter(|id| !seen.contains(id))
        .copied()
        .collect();
    for id in stale {
        if let Some(entity) = pool.remove(&id) {
            commands.entity(entity).despawn();
        }
    }
}

/// Atlas key of a power-up sprite.
fn power_up_key(name: PowerUpName) -> &'static str {
    match name {
        PowerUpName::Tank => "powerup/tank",
        PowerUpName::Star => "powerup/star",
        PowerUpName::Grenade => "powerup/grenade",
        PowerUpName::Timer => "powerup/timer",
        PowerUpName::Helmet => "powerup/helmet",
        PowerUpName::Shovel => "powerup/shovel",
    }
}

/// Atlas key of a spawn-star shape.
fn flicker_key(shape: FlickerShape) -> &'static str {
    match shape {
        FlickerShape::Zero => "flicker/0",
        FlickerShape::One => "flicker/1",
        FlickerShape::Two => "flicker/2",
        FlickerShape::Three => "flicker/3",
    }
}

/// Mirrors the entity lists of the snapshot into their layers.
pub(crate) fn sync_entities(
    mut commands: Commands,
    view: Res<StageView>,
    mut pools: ResMut<SpritePools>,
    atlas: Res<SharedAtlas>,
    layers: Query<(Entity, &LayerEntity)>,
) {
    let Some(snapshot) = &view.snapshot else {
        return;
    };
    let layers = layer_entities(&layers);

    if let (Some(layer), Ok(handle)) = (find_layer(&layers, Layer::Bullet), atlas.0.get("bullet")) {
        let items: Vec<&Bullet> = snapshot
            .bullets
            .iter()
            .filter(|bullet| !bullet.dead)
            .collect();
        let ids: Vec<u64> = items.iter().map(|bullet| bullet.id).collect();
        reconcile(&mut commands, &mut pools.bullets, &ids, layer, |commands| {
            commands.spawn(Sprite::default()).id()
        });
        for bullet in items {
            if let Some(entity) = pools.bullets.get(&bullet.id) {
                commands.entity(*entity).insert((
                    Sprite::from_image(handle.clone()),
                    Transform::from_xyz(bullet.x as f32, bullet.y as f32, 0.0),
                ));
            }
        }
    }

    if let Some(layer) = find_layer(&layers, Layer::PowerUp) {
        let items: Vec<&PowerUp> = snapshot
            .power_ups
            .iter()
            .filter(|power_up| !power_up.dead)
            .collect();
        let ids: Vec<u64> = items.iter().map(|power_up| power_up.id).collect();
        reconcile(
            &mut commands,
            &mut pools.power_ups,
            &ids,
            layer,
            |commands| commands.spawn(Sprite::default()).id(),
        );
        for power_up in items {
            let Some(entity) = pools.power_ups.get(&power_up.id) else {
                continue;
            };
            let key = power_up_key(power_up.name);
            let Ok(handle) = atlas.0.get(key) else {
                bevy::log::error!(key, "missing power-up texture");
                continue;
            };
            commands.entity(*entity).insert((
                Sprite::from_image(handle),
                Transform::from_xyz(power_up.x as f32, power_up.y as f32, 0.0),
                if power_up.visible {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                },
            ));
        }
    }

    if let Some(layer) = find_layer(&layers, Layer::Flicker) {
        let items: Vec<&Flicker> = snapshot
            .flickers
            .iter()
            .filter(|flicker| !flicker.done)
            .collect();
        let ids: Vec<u64> = items.iter().map(|flicker| flicker.id).collect();
        reconcile(
            &mut commands,
            &mut pools.flickers,
            &ids,
            layer,
            |commands| commands.spawn(Sprite::default()).id(),
        );
        for flicker in items {
            let Some(entity) = pools.flickers.get(&flicker.id) else {
                continue;
            };
            let key = flicker_key(flicker.shape());
            if let Ok(handle) = atlas.0.get(key) {
                commands.entity(*entity).insert((
                    Sprite::from_image(handle),
                    Transform::from_xyz(flicker.x() as f32, flicker.y() as f32, 0.0),
                ));
            }
        }
    }

    if let Some(layer) = find_layer(&layers, Layer::Score) {
        let items: Vec<&ScorePopup> = snapshot
            .score_popups
            .iter()
            .filter(|popup| !popup.done)
            .collect();
        let ids: Vec<u64> = items.iter().map(|popup| popup.id).collect();
        reconcile(
            &mut commands,
            &mut pools.score_popups,
            &ids,
            layer,
            |commands| commands.spawn(Sprite::default()).id(),
        );
        for popup in items {
            let Some(entity) = pools.score_popups.get(&popup.id) else {
                continue;
            };
            let key = format!("score/{}", popup.score);
            let Ok(handle) = atlas.0.get(&key) else {
                bevy::log::error!(key, "missing score texture");
                continue;
            };
            commands.entity(*entity).insert((
                Sprite::from_image(handle),
                Transform::from_xyz(popup.x as f32, popup.y as f32, 0.0),
                if popup.visible() {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                },
            ));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/stage.rs"]
mod tests;
