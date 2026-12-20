use super::*;
use crate::render::RenderPlugin;

fn texture_size(key: &str) -> (u32, u32) {
    let spec = catalog()
        .into_iter()
        .find(|spec| spec.key == key)
        .expect("key is in the catalog");
    (spec.width, spec.height)
}

#[test]
fn test_catalog_has_every_key() {
    let catalog = catalog();
    assert_eq!(catalog.len(), 96);
    let keys: std::collections::BTreeSet<&str> =
        catalog.iter().map(|spec| spec.key.as_str()).collect();
    assert_eq!(keys.len(), 96);
    assert!(keys.contains("brick/true"));
    assert!(keys.contains("brick/false"));
    assert!(keys.contains("steel"));
    assert!(keys.contains("river/1"));
    assert!(keys.contains("tank/player/basic/yellow/0"));
    assert!(keys.contains("tank/bot/armor/red/1"));
    assert!(keys.contains("explosion/b1"));
    assert!(keys.contains("powerup/shovel"));
    assert!(keys.contains("flicker/3"));
    assert!(keys.contains("helmet/1"));
    assert!(keys.contains("score/500"));
}

#[test]
fn test_catalog_native_sizes() {
    assert_eq!(texture_size("brick/true"), (4, 4));
    assert_eq!(texture_size("steel"), (8, 8));
    assert_eq!(texture_size("bullet"), (3, 3));
    assert_eq!(texture_size("river/0"), (16, 16));
    assert_eq!(texture_size("explosion/s2"), (16, 16));
    assert_eq!(texture_size("explosion/b0"), (32, 32));
    assert_eq!(texture_size("tank/bot/power/silver/1"), (16, 16));
}

#[test]
fn test_build_registers_every_texture() {
    let mut images = Assets::<Image>::default();
    let atlas = SpriteAtlas::build(&mut images);
    assert_eq!(atlas.len(), 96);
    assert_eq!(images.len(), 96);
    assert!(!atlas.is_empty());
    let handle = atlas.get("bullet").expect("bullet is registered");
    let image = images.get(&handle).expect("image exists");
    assert_eq!(image.width(), 3);
    assert_eq!(image.height(), 3);
    assert!(image.data.as_ref().is_some_and(|data| data
        .chunks(4)
        .all(|pixel| pixel == [0xad, 0xad, 0xad, 0xff])));
}

#[test]
fn test_rasterizes_slice_art() {
    let mut images = Assets::<Image>::default();
    let atlas = SpriteAtlas::build(&mut images);
    let mut keys: Vec<String> = vec![String::from("bullet")];
    for shape in ["s0", "s1", "s2", "b0", "b1"] {
        keys.push(format!("explosion/{shape}"));
    }
    for name in ["tank", "star", "grenade", "timer", "helmet", "shovel"] {
        keys.push(format!("powerup/{name}"));
    }
    for frame in 0..4 {
        keys.push(format!("flicker/{frame}"));
    }
    for frame in 0..2 {
        keys.push(format!("helmet/{frame}"));
    }
    for score in [100, 200, 300, 400, 500] {
        keys.push(format!("score/{score}"));
    }
    for key in keys {
        let canvas = atlas.canvas(&key).expect("key is registered");
        assert!(
            canvas.pixels().chunks(4).any(|pixel| pixel[3] != 0),
            "{key} is blank"
        );
    }
}

#[test]
fn test_rasterizes_tank_art() {
    let mut images = Assets::<Image>::default();
    let atlas = SpriteAtlas::build(&mut images);
    let tank_keys: Vec<String> = catalog()
        .into_iter()
        .map(|spec| spec.key)
        .filter(|key| key.starts_with("tank/"))
        .collect();
    assert_eq!(tank_keys.len(), 64);
    for key in tank_keys {
        let canvas = atlas.canvas(&key).expect("key is registered");
        assert!(
            canvas.pixels().chunks(4).any(|pixel| pixel[3] != 0),
            "{key} is blank"
        );
    }
}

#[test]
fn test_missing_key_fails_fast() {
    let mut images = Assets::<Image>::default();
    let atlas = SpriteAtlas::build(&mut images);
    let error = atlas.get("missing").expect_err("key is absent");
    assert_eq!(
        error.to_string(),
        "SpriteAtlas: texture not found for key \"missing\""
    );
    assert!(!atlas.has("missing"));
    assert!(atlas.has("steel"));
}

#[test]
fn test_shared_atlas_is_one_singleton() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.insert_resource(Assets::<Image>::default());
    app.add_plugins(RenderPlugin);
    app.update();
    let shared = app.world().resource::<SharedAtlas>();
    assert_eq!(shared.0.len(), 96);
    assert!(app.world().get_resource::<SpriteAtlas>().is_none());
}
