use super::*;

fn pixel_at(canvas: &PixelCanvas, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * canvas.width() + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&canvas.pixels()[index..index + 4]);
    pixel
}

fn solid(size: u32, color: Color) -> PixelCanvas {
    let mut canvas = PixelCanvas::new(size, size);
    canvas.rect(0, 0, size, size, color);
    canvas
}

fn atlas() -> SpriteAtlas {
    let mut canvases = std::collections::BTreeMap::new();
    canvases.insert(String::from("brick/true"), solid(4, Color::WHITE));
    canvases.insert(String::from("brick/false"), solid(4, Color::WHITE));
    canvases.insert(String::from("steel"), solid(8, Color::WHITE));
    canvases.insert(String::from("river/0"), solid(16, Color::WHITE));
    canvases.insert(String::from("snow"), solid(16, Color::WHITE));
    canvases.insert(String::from("forest"), solid(16, Color::WHITE));
    canvases.insert(String::from("eagle/initial"), solid(16, Color::WHITE));
    for index in 0..4 {
        canvases.insert(format!("flicker/{index}"), solid(16, Color::WHITE));
    }
    for key in [
        "explosion/s0",
        "explosion/s1",
        "explosion/s2",
        "explosion/b0",
        "explosion/b1",
    ] {
        canvases.insert(String::from(key), solid(16, Color::WHITE));
    }
    canvases.insert(
        String::from("tank/player/basic/yellow/0"),
        solid(16, Color::WHITE),
    );
    for level in ["basic", "fast", "power", "armor"] {
        canvases.insert(
            format!("tank/bot/{level}/silver/0"),
            solid(16, Color::WHITE),
        );
    }
    for key in POWER_UP_KEYS {
        canvases.insert(String::from(key), solid(16, Color::WHITE));
    }
    for key in SCORE_KEYS {
        canvases.insert(String::from(key), solid(16, Color::WHITE));
    }
    SpriteAtlas::from_canvases(canvases)
}

#[test]
fn test_tab_order_and_nav() {
    assert_eq!(
        GalleryTab::ALL,
        [
            GalleryTab::Tanks,
            GalleryTab::Texts,
            GalleryTab::Fire,
            GalleryTab::Misc,
            GalleryTab::TitleScene,
            GalleryTab::Statistics,
            GalleryTab::Gameover,
            GalleryTab::Info,
        ]
    );
    let xs: Vec<i32> = GalleryTab::ALL.into_iter().map(nav_x).collect();
    assert_eq!(xs, vec![0, 24, 48, 68, 88, 136, 180, 216]);
}

#[test]
fn test_header_buttons() {
    let first = header_buttons(GalleryTab::Tanks);
    assert_eq!(first[0].label, "prev");
    assert!(!first[0].enabled);
    assert!(first[1].enabled);
    assert_eq!(first[1].x, 40);
    assert_eq!(first[2].x, 80);
    let last = header_buttons(GalleryTab::Info);
    assert!(last[0].enabled);
    assert!(!last[1].enabled);
}

#[test]
fn test_key_navigation() {
    let mut gallery = Gallery::new(GalleryTab::Tanks);
    assert_eq!(gallery.handle_key(MenuKey::Left), GalleryAction::None);
    assert_eq!(
        gallery.handle_key(MenuKey::Right),
        GalleryAction::Tab(GalleryTab::Texts)
    );
    assert_eq!(gallery.handle_key(MenuKey::Back), GalleryAction::Back);
    assert_eq!(gallery.handle_key(MenuKey::Up), GalleryAction::None);
    let mut last = Gallery::new(GalleryTab::Info);
    assert_eq!(last.handle_key(MenuKey::Right), GalleryAction::None);
}

#[test]
fn test_fire_tab_pauses_and_remounts() {
    let mut gallery = Gallery::new(GalleryTab::Fire);
    let demo = gallery.fire().expect("fire demo");
    assert!(!demo.paused);
    gallery.handle_key(MenuKey::Confirm);
    assert!(gallery.fire().expect("fire demo").paused);
    gallery.handle_key(MenuKey::Confirm);
    assert!(!gallery.fire().expect("fire demo").paused);
    gallery.advance(1000.0);
    assert!(gallery.fire().expect("fire demo").time > 0.0);
    gallery.switch(GalleryTab::Info);
    assert!(gallery.fire().is_none());
    gallery.switch(GalleryTab::Fire);
    assert_eq!(gallery.fire().expect("fire demo").time, 0.0);
}

#[test]
fn test_switch_remounts_statistics() {
    let mut gallery = Gallery::new(GalleryTab::Statistics);
    assert!(gallery.statistics().is_some());
    let initial = gallery.statistics().expect("animation").view().counts[0];
    assert_eq!(initial.basic, -1);
    gallery.advance(100_000.0);
    let advanced = gallery.statistics().expect("animation").view().counts[0];
    assert!(advanced.basic >= 0);
    assert!(gallery.switch(GalleryTab::Texts));
    assert!(
        !gallery.switch(GalleryTab::Texts),
        "same tab does not remount"
    );
    assert!(gallery.switch(GalleryTab::Statistics));
    let remounted = gallery.statistics().expect("animation").view().counts[0];
    assert_eq!(remounted.basic, -1, "switching remounts the tab content");
}

#[test]
fn test_renders_every_tab() {
    let atlas = atlas();
    let store = UiStore::default();
    for tab in GalleryTab::ALL {
        let gallery = Gallery::new(tab);
        let canvas = render_gallery(&gallery, &atlas, &store, 0.0).expect("render");
        assert_eq!(canvas.width(), 256);
        assert_eq!(canvas.height(), 240);
        assert_eq!(pixel_at(&canvas, 0, 0), [0x33, 0x33, 0x33, 0xff]);
        let title = (8..16u32)
            .flat_map(|y| (8..40u32).map(move |x| (x, y)))
            .any(|(x, y)| pixel_at(&canvas, x, y) == [0xdd, 0x26, 0x64, 0xff]);
        assert!(title, "{tab:?} has a pink title");
    }
}

#[test]
fn test_texts_tab_is_doubled() {
    let atlas = atlas();
    let store = UiStore::default();
    let gallery = Gallery::new(GalleryTab::Texts);
    let canvas = render_gallery(&gallery, &atlas, &store, 0.0).expect("render");
    let orange = (64..96u32)
        .flat_map(|y| (8..128u32).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x, y) == [0xfe, 0xac, 0x4e, 0xff]);
    assert!(orange, "the specimen is orange");
}

#[test]
fn test_misc_tab_panel() {
    let atlas = atlas();
    let store = UiStore::default();
    let gallery = Gallery::new(GalleryTab::Misc);
    let canvas = render_gallery(&gallery, &atlas, &store, 0.0).expect("render");
    assert_eq!(pixel_at(&canvas, 16, 48), [0x75, 0x75, 0x75, 0xff]);
    assert_eq!(pixel_at(&canvas, 35, 179), [0x75, 0x75, 0x75, 0xff]);
}

#[test]
fn test_info_tab_is_neutral() {
    for content in [INFO_FIRST, INFO_BYLINE, INFO_WELCOME] {
        let lowered = content.to_lowercase();
        assert!(!lowered.contains("feichao"));
        assert!(!content.contains("battle-city.js.org"));
    }
    let atlas = atlas();
    let store = UiStore::default();
    let gallery = Gallery::new(GalleryTab::Info);
    let canvas = render_gallery(&gallery, &atlas, &store, 0.0).expect("render");
    let version_row = (136..144u32)
        .flat_map(|y| (8..200u32).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x, y) == [0x99, 0x99, 0x99, 0xff]);
    assert!(version_row, "version and build are gray");
}
