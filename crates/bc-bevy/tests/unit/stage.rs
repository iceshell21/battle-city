use super::*;
use std::collections::BTreeMap;

use bc_core::map::stage::parse_stage_map;
use bevy::transform::TransformPlugin;

use crate::render::RenderPlugin;

fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin));
    app.insert_resource(Assets::<Image>::default());
    app.add_plugins(RenderPlugin);
    app
}

fn stage_map(entries: &[(usize, usize, &str)]) -> TerrainMap {
    let mut rows: Vec<Vec<&str>> = vec![vec!["x"; 13]; 13];
    for (row, col, token) in entries {
        rows[*row][*col] = token;
    }
    let rows: Vec<String> = rows.iter().map(|items| items.join(" ")).collect();
    parse_stage_map(&rows).expect("map parses")
}

fn layer_counts(app: &mut App) -> BTreeMap<Layer, usize> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &LayerEntity)>();
    let layers: Vec<(Entity, Layer)> = query
        .iter(world)
        .map(|(entity, marker)| (entity, marker.0))
        .collect();
    let mut counts = BTreeMap::new();
    for (entity, layer) in layers {
        let children = world
            .get::<Children>(entity)
            .map(|children| children.len())
            .unwrap_or(0);
        counts.insert(layer, children);
    }
    counts
}

fn sprite_image(app: &App, entity: Entity) -> Handle<Image> {
    app.world()
        .get::<Sprite>(entity)
        .map(|sprite| sprite.image.clone())
        .expect("sprite exists")
}

fn terrain_image(app: &App) -> Handle<Image> {
    let entity = app
        .world()
        .resource::<StageRender>()
        .terrain_sprite
        .expect("terrain sprite mounted");
    sprite_image(app, entity)
}

fn river_image(app: &App) -> Handle<Image> {
    let entity = app
        .world()
        .resource::<StageRender>()
        .river_sprite
        .expect("river sprite mounted");
    sprite_image(app, entity)
}

fn eagle_image(app: &App) -> Handle<Image> {
    let entity = app
        .world()
        .resource::<StageRender>()
        .eagle_sprite
        .expect("eagle sprite mounted");
    sprite_image(app, entity)
}

#[test]
fn test_mounts_stage_once() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[(12, 6, "e"), (0, 0, "bf")]));
    app.update();
    let counts = layer_counts(&mut app);
    assert_eq!(counts.get(&Layer::Terrain), Some(&2));
    assert_eq!(counts.get(&Layer::River), Some(&1));
    assert_eq!(counts.get(&Layer::Forest), Some(&1));
    assert_eq!(counts.get(&Layer::Tank), Some(&0));
    app.update();
    assert_eq!(layer_counts(&mut app), counts);
}

#[test]
fn test_mount_resets_layers() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[(12, 6, "e"), (0, 0, "bf")]));
    app.update();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[(1, 1, "tf")]));
    app.update();
    let counts = layer_counts(&mut app);
    assert_eq!(counts.get(&Layer::Terrain), Some(&1));
    assert!(app.world().resource::<StageRender>().eagle_sprite.is_none());
}

#[test]
fn test_places_eagle_initial() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[(12, 6, "e")]));
    app.update();
    let entity = app
        .world()
        .resource::<StageRender>()
        .eagle_sprite
        .expect("eagle sprite");
    let transform = app.world().get::<Transform>(entity).expect("transform");
    assert_eq!(transform.translation, Vec3::new(104.0, 200.0, 1.0));
    let initial = app
        .world()
        .resource::<SharedAtlas>()
        .0
        .get("eagle/initial")
        .expect("initial texture");
    assert_eq!(sprite_image(&app, entity), initial);
}

#[test]
fn test_river_animates_with_simulation_time() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[(0, 0, "r")]));
    app.update();
    let first = river_image(&app);
    app.world_mut().resource_mut::<StageView>().set_time(599.0);
    app.update();
    assert_eq!(river_image(&app), first);
    app.world_mut().resource_mut::<StageView>().set_time(600.0);
    app.update();
    assert_ne!(river_image(&app), first);
    app.world_mut().resource_mut::<StageView>().set_time(1200.0);
    app.update();
    assert_eq!(river_image(&app), first);
}

#[test]
fn test_terrain_rebakes_on_version_change() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[(0, 0, "bf")]));
    app.update();
    let before = terrain_image(&app);
    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .map
        .remove_bricks(&[0]);
    app.update();
    let after = terrain_image(&app);
    assert_ne!(before, after);
    app.update();
    assert_eq!(terrain_image(&app), after);
}

#[test]
fn test_eagle_swaps_once_and_resets_on_mount() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[(12, 6, "e")]));
    app.update();
    let initial = eagle_image(&app);
    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .map
        .destroy_eagle();
    app.update();
    let broken = eagle_image(&app);
    assert_ne!(broken, initial);
    app.update();
    assert_eq!(eagle_image(&app), broken);
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[(12, 6, "e")]));
    app.update();
    assert_eq!(eagle_image(&app), initial);
}

#[test]
fn test_previews_first_builtin_stage() {
    let mut app = test_app();
    app.add_systems(Startup, preview_stage);
    app.update();
    let view = app.world().resource::<StageView>();
    assert_eq!(view.generation, 1);
    let snapshot = view.snapshot.as_ref().expect("preview stage");
    assert!(snapshot.map.eagle().is_some());
    assert_eq!(snapshot.time, 0.0);
}
