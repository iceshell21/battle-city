use super::*;
use std::collections::BTreeMap;

use bc_core::entities::{BulletInit, ExplosionKind, Tank};
use bc_core::map::stage::parse_stage_map;
use bc_core::types::{Direction, TankSide};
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
    assert_eq!(transform.translation, Vec3::new(104.0, -200.0, 1.0));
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

fn bullet(id: u64, x: f64, y: f64) -> Bullet {
    Bullet::new(
        id,
        BulletInit {
            side: TankSide::Bot,
            tank_id: 9,
            direction: Direction::Right,
            speed: 0.1,
            power: 1,
            x,
            y,
        },
    )
}

fn first_child(app: &mut App, layer: Layer) -> Option<Entity> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &LayerEntity)>();
    let entity = query
        .iter(world)
        .find(|(_, marker)| marker.0 == layer)
        .map(|(entity, _)| entity)?;
    world
        .get::<Children>(entity)
        .and_then(|children| children.first().copied())
}

#[test]
fn test_syncs_bullet_pool_by_id() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[]));
    app.update();
    assert_eq!(layer_counts(&mut app).get(&Layer::Bullet), Some(&0));

    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .bullets
        .push(bullet(1, 32.0, 48.0));
    app.update();
    assert_eq!(layer_counts(&mut app).get(&Layer::Bullet), Some(&1));

    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .bullets
        .push(bullet(2, 64.0, 80.0));
    app.update();
    assert_eq!(layer_counts(&mut app).get(&Layer::Bullet), Some(&2));

    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .bullets
        .retain(|bullet| bullet.id == 2);
    app.update();
    assert_eq!(layer_counts(&mut app).get(&Layer::Bullet), Some(&1));
    let remaining = first_child(&mut app, Layer::Bullet).expect("remaining bullet");
    let transform = app.world().get::<Transform>(remaining).expect("transform");
    assert_eq!(transform.translation, Vec3::new(64.0, -80.0, 0.0));
    assert_eq!(
        app.world().get::<Anchor>(remaining),
        Some(&Anchor::TOP_LEFT)
    );
}

#[test]
fn test_snaps_sprite_positions_to_pixels() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[]));
    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .bullets
        .push(bullet(1, 64.4, 80.6));
    app.update();
    let entity = first_child(&mut app, Layer::Bullet).expect("bullet");
    let transform = app.world().get::<Transform>(entity).expect("transform");
    assert_eq!(transform.translation, Vec3::new(64.0, -81.0, 0.0));
}

#[test]
fn test_syncs_power_up_visibility() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[]));
    let mut power_up = PowerUp::new(1, PowerUpName::Star, 64.0, 96.0);
    power_up.visible = false;
    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .power_ups
        .push(power_up);
    app.update();
    let entity = first_child(&mut app, Layer::PowerUp).expect("power-up");
    assert!(matches!(
        app.world().get::<Visibility>(entity),
        Some(Visibility::Hidden)
    ));
    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .power_ups[0]
        .visible = true;
    app.update();
    assert!(matches!(
        app.world().get::<Visibility>(entity),
        Some(Visibility::Visible)
    ));
    let image = app
        .world()
        .get::<Sprite>(entity)
        .map(|sprite| sprite.image.clone())
        .expect("sprite");
    let expected = app
        .world()
        .resource::<SharedAtlas>()
        .0
        .get("powerup/star")
        .expect("texture");
    assert_eq!(image, expected);
    assert_eq!(app.world().get::<Anchor>(entity), Some(&Anchor::TOP_LEFT));
}

#[test]
fn test_tears_down_stage_on_exit() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[(12, 6, "e")]));
    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .bullets
        .push(bullet(1, 0.0, 0.0));
    app.update();
    assert_eq!(layer_counts(&mut app).get(&Layer::Terrain), Some(&2));
    app.world_mut().write_message(AppExit::Success);
    app.update();
    let counts = layer_counts(&mut app);
    assert!(counts.values().all(|count| *count == 0));
    assert_eq!(app.world().resource::<SharedAtlas>().0.len(), 96);
}

#[test]
fn test_syncs_tank_sprite_and_tread() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[]));
    let mut tank = Tank::new(1, TankSide::Player, 32.0, 48.0);
    tank.direction = Direction::Right;
    tank.moving = true;
    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .tanks
        .push(tank.clone());
    app.update();
    let entity = first_child(&mut app, Layer::Tank).expect("tank");
    let transform = app.world().get::<Transform>(entity).expect("transform");
    assert_eq!(transform.translation, Vec3::new(40.0, -56.0, 0.0));
    let (_, _, rotation) = transform.rotation.to_euler(EulerRot::XYZ);
    assert!((rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    let sprite = |app: &App| {
        app.world()
            .get::<Sprite>(entity)
            .map(|sprite| sprite.image.clone())
            .expect("sprite")
    };
    let expected = |app: &App, shape: u32| {
        let time = app
            .world()
            .resource::<StageView>()
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.time)
            .unwrap_or(0.0);
        app.world()
            .resource::<SharedAtlas>()
            .0
            .get(&tank::tank_key(&tank, time, shape))
            .expect("tank texture")
    };
    assert_eq!(sprite(&app), expected(&app, 0));

    app.world_mut().resource_mut::<StageView>().set_time(80.0);
    app.update();
    assert_eq!(sprite(&app), expected(&app, 1));

    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .tanks[0]
        .moving = false;
    app.world_mut().resource_mut::<StageView>().set_time(160.0);
    app.update();
    assert_eq!(sprite(&app), expected(&app, 1));
}

#[test]
fn test_syncs_time_dependent_tank_color() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[]));
    let mut tank = Tank::new(1, TankSide::Bot, 32.0, 48.0);
    tank.with_power_up = true;
    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .tanks
        .push(tank);
    app.update();
    let entity = first_child(&mut app, Layer::Tank).expect("tank");
    let image = |app: &App| {
        app.world()
            .get::<Sprite>(entity)
            .map(|sprite| sprite.image.clone())
            .expect("sprite")
    };
    let texture = |app: &App, key: &str| {
        app.world()
            .resource::<SharedAtlas>()
            .0
            .get(key)
            .expect("texture")
    };
    assert_eq!(image(&app), texture(&app, "tank/bot/basic/red/0"));
    app.world_mut()
        .resource_mut::<StageView>()
        .set_time(frame(8));
    app.update();
    assert_eq!(image(&app), texture(&app, "tank/bot/basic/silver/0"));
}

#[test]
fn test_syncs_helmet_blink() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[]));
    let mut tank = Tank::new(1, TankSide::Player, 32.0, 48.0);
    tank.helmet_duration = 100.0;
    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .tanks
        .push(tank);
    app.update();
    let entity = first_child(&mut app, Layer::Helmet).expect("helmet");
    let image = |app: &App| {
        app.world()
            .get::<Sprite>(entity)
            .map(|sprite| sprite.image.clone())
            .expect("sprite")
    };
    let expected = |app: &App, blink: usize| {
        app.world()
            .resource::<SharedAtlas>()
            .0
            .get(&format!("helmet/{blink}"))
            .expect("helmet texture")
    };
    assert_eq!(image(&app), expected(&app, 0));
    assert_eq!(app.world().get::<Anchor>(entity), Some(&Anchor::TOP_LEFT));
    app.world_mut()
        .resource_mut::<StageView>()
        .set_time(frame(2));
    app.update();
    assert_eq!(image(&app), expected(&app, 1));
    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .tanks[0]
        .helmet_duration = 0.0;
    app.update();
    assert_eq!(layer_counts(&mut app).get(&Layer::Helmet), Some(&0));
}

#[test]
fn test_syncs_explosion_sprite() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[]));
    let explosion = Explosion::new(
        1,
        bc_core::types::Point { x: 64.0, y: 96.0 },
        ExplosionKind::Big,
    );
    let expected_key = explosion_key(explosion.shape()).to_string();
    app.world_mut()
        .resource_mut::<StageView>()
        .snapshot
        .as_mut()
        .expect("snapshot")
        .explosions
        .push(explosion);
    app.update();
    let entity = first_child(&mut app, Layer::Explosion).expect("explosion");
    let transform = app.world().get::<Transform>(entity).expect("transform");
    assert_eq!(transform.translation, Vec3::new(64.0, -96.0, 0.0));
    let anchor = app
        .world()
        .get::<Anchor>(entity)
        .copied()
        .unwrap_or_default();
    assert_eq!(anchor, Anchor::CENTER);
    let image = app
        .world()
        .get::<Sprite>(entity)
        .map(|sprite| sprite.image.clone())
        .expect("sprite");
    let expected = app
        .world()
        .resource::<SharedAtlas>()
        .0
        .get(&expected_key)
        .expect("explosion texture");
    assert_eq!(image, expected);
}

#[test]
fn test_syncs_flicker_and_score_textures() {
    let mut app = test_app();
    app.world_mut()
        .resource_mut::<StageView>()
        .set_stage(stage_map(&[]));
    let flicker = Flicker::new(1, Tank::new(5, TankSide::Bot, 32.0, 48.0));
    let expected_flicker = flicker_key(flicker.shape()).to_string();
    let popup = ScorePopup::new(2, 500, 10.0, 20.0, 0.0);
    {
        let mut view = app.world_mut().resource_mut::<StageView>();
        let snapshot = view.snapshot.as_mut().expect("snapshot");
        snapshot.flickers.push(flicker);
        snapshot.score_popups.push(popup);
    }
    app.update();
    let flicker_entity = first_child(&mut app, Layer::Flicker).expect("flicker");
    let score_entity = first_child(&mut app, Layer::Score).expect("score");
    let flicker_image = app
        .world()
        .get::<Sprite>(flicker_entity)
        .map(|sprite| sprite.image.clone())
        .expect("flicker sprite");
    let score_image = app
        .world()
        .get::<Sprite>(score_entity)
        .map(|sprite| sprite.image.clone())
        .expect("score sprite");
    let atlas = &app.world().resource::<SharedAtlas>().0;
    assert_eq!(
        flicker_image,
        atlas.get(&expected_flicker).expect("flicker texture")
    );
    assert_eq!(score_image, atlas.get("score/500").expect("score texture"));
    assert_eq!(
        app.world().get::<Anchor>(flicker_entity),
        Some(&Anchor::TOP_LEFT)
    );
    assert_eq!(
        app.world().get::<Anchor>(score_entity),
        Some(&Anchor::TOP_LEFT)
    );
}
