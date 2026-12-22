use super::*;
use bevy::transform::TransformPlugin;
use bevy::window::{PrimaryWindow, WindowResolution};

fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin));
    app.insert_resource(Assets::<Image>::default());
    app.add_plugins(RenderPlugin);
    app
}

#[test]
fn test_screen_constants_match_layout() {
    assert_eq!(SCREEN_WIDTH, 256.0);
    assert_eq!(SCREEN_HEIGHT, 240.0);
    assert_eq!(ZOOM_LEVEL, 2.0);
    assert_eq!(WINDOW_WIDTH as f32, SCREEN_WIDTH * ZOOM_LEVEL);
    assert_eq!(WINDOW_HEIGHT as f32, SCREEN_HEIGHT * ZOOM_LEVEL);
    assert_eq!(FIELD_SIZE, 208.0);
    assert_eq!(FIELD_ORIGIN, Vec2::new(16.0, 16.0));
    assert_eq!(
        SCREEN_COLOR,
        Color::srgb(117.0 / 255.0, 117.0 / 255.0, 117.0 / 255.0)
    );
    assert_eq!(FIELD_COLOR, Color::BLACK);
}

#[test]
fn test_layer_order_is_ascending() {
    let zs: Vec<f32> = Layer::ALL.iter().map(|layer| layer.z()).collect();
    assert!(zs.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(Layer::ALL.len(), 10);
}

#[test]
fn test_root_scales_logical_space() {
    let mut app = test_app();
    app.update();
    let mut query = app.world_mut().query::<(&RenderRoot, &Transform)>();
    let (_, transform) = query.iter(app.world()).next().expect("render root");
    assert_eq!(transform.scale, Vec3::splat(ZOOM_LEVEL));
    assert_eq!(transform.translation, Vec3::new(-256.0, -240.0, 0.0));
}

#[test]
fn test_battlefield_sits_at_field_origin() {
    let mut app = test_app();
    app.update();
    let mut query = app.world_mut().query::<(&Battlefield, &Transform)>();
    let (_, transform) = query.iter(app.world()).next().expect("battlefield");
    assert_eq!(
        transform.translation,
        Vec3::new(FIELD_ORIGIN.x, SCREEN_HEIGHT - FIELD_ORIGIN.y, 0.0)
    );
}

#[test]
fn test_root_transform_fits_window() {
    let exact = root_transform(512.0, 480.0);
    assert_eq!(exact.translation, Vec3::new(-256.0, -240.0, 0.0));
    assert_eq!(exact.scale, Vec3::splat(2.0));

    let wide = root_transform(1024.0, 480.0);
    assert_eq!(wide.scale, Vec3::splat(2.0));
    assert_eq!(wide.translation, Vec3::new(-256.0, -240.0, 0.0));

    let large = root_transform(1920.0, 1080.0);
    assert_eq!(large.scale, Vec3::splat(4.5));
    assert_eq!(large.translation, Vec3::new(-576.0, -540.0, 0.0));

    let small = root_transform(256.0, 240.0);
    assert_eq!(small.scale, Vec3::splat(1.0));
    assert_eq!(small.translation, Vec3::new(-128.0, -120.0, 0.0));

    let degenerate = root_transform(0.0, 0.0);
    assert_eq!(degenerate.scale, Vec3::splat(ZOOM_LEVEL));
}

#[test]
fn test_fits_root_to_window() {
    let mut app = test_app();
    app.world_mut().spawn((
        Window {
            resolution: WindowResolution::new(1024, 768),
            ..default()
        },
        PrimaryWindow,
    ));
    app.update();
    let world = app.world_mut();
    let mut query = world.query::<(&RenderRoot, &Transform)>();
    let (_, transform) = query.iter(world).next().expect("render root");
    let expected = root_transform(1024.0, 768.0);
    assert_eq!(transform.translation, expected.translation);
    assert_eq!(transform.scale, expected.scale);
}

#[test]
fn test_screen_background_is_centered_in_the_window() {
    let mut app = test_app();
    app.update();
    let world = app.world_mut();
    let mut query = world.query::<(&GlobalTransform, &ScreenBackground)>();
    let (global, _) = query.iter(world).next().expect("screen background");
    assert_eq!(
        global.translation(),
        Vec3::new(0.0, 0.0, SCREEN_Z * ZOOM_LEVEL)
    );
}

#[test]
fn test_battlefield_top_left_is_on_screen() {
    let mut app = test_app();
    app.update();
    let world = app.world_mut();
    let mut query = world.query::<(&GlobalTransform, &Battlefield)>();
    let (global, _) = query.iter(world).next().expect("battlefield");
    assert_eq!(global.translation(), Vec3::new(-224.0, 208.0, 0.0));
}

#[test]
fn test_screen_background_covers_logical_screen() {
    let mut app = test_app();
    app.update();
    let mut query = app
        .world_mut()
        .query::<(&Sprite, &Transform, &ScreenBackground)>();
    let (sprite, transform, _) = query.iter(app.world()).next().expect("screen background");
    assert_eq!(
        sprite.custom_size,
        Some(Vec2::new(SCREEN_WIDTH, SCREEN_HEIGHT))
    );
    assert_eq!(sprite.color, SCREEN_COLOR);
    assert_eq!(transform.translation, Vec3::new(128.0, 120.0, SCREEN_Z));
}

#[test]
fn test_battlefield_background_covers_field() {
    let mut app = test_app();
    app.update();
    let mut query = app
        .world_mut()
        .query::<(&Sprite, &Transform, &BattlefieldBackground)>();
    let (sprite, transform, _) = query
        .iter(app.world())
        .next()
        .expect("battlefield background");
    assert_eq!(sprite.custom_size, Some(Vec2::splat(FIELD_SIZE)));
    assert_eq!(sprite.color, FIELD_COLOR);
    assert_eq!(transform.translation, Vec3::new(104.0, -104.0, FIELD_Z));
}

#[test]
fn test_battlefield_spawns_every_layer() {
    let mut app = test_app();
    app.update();
    let world = app.world_mut();
    let mut query = world.query::<(&LayerEntity, &Transform)>();
    let mut layers: Vec<(f32, Layer)> = query
        .iter(world)
        .map(|(marker, transform)| (transform.translation.z, marker.0))
        .collect();
    layers.sort_by(|a, b| a.0.total_cmp(&b.0));
    let ordered: Vec<Layer> = layers.into_iter().map(|(_, layer)| layer).collect();
    assert_eq!(ordered, Layer::ALL.to_vec());
}
