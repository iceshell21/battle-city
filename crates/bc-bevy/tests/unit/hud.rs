use super::*;
use bevy::transform::TransformPlugin;

use crate::render::RenderPlugin;

fn test_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin));
    app.insert_resource(Assets::<Image>::default());
    app.add_plugins(RenderPlugin);
    app
}

fn hud_entity(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<HudLayer>>();
    query.single(world).expect("hud layer")
}

#[test]
fn test_mounts_hud_overlay_and_rebakes_on_change() {
    let mut app = test_app();
    app.update();
    let entity = hud_entity(&mut app);
    let transform = app.world().get::<Transform>(entity).expect("transform");
    assert_eq!(transform.translation, Vec3::new(128.0, 120.0, 10.0));
    let image = |app: &App| {
        app.world()
            .get::<Sprite>(entity)
            .map(|sprite| sprite.image.clone())
    };
    let first = image(&app).expect("sprite image");
    app.update();
    assert_eq!(image(&app), Some(first.clone()));
    {
        let mut view = app.world_mut().resource_mut::<HudView>();
        view.hud_visible = true;
        view.remaining_bots = 1;
    }
    app.update();
    let second = image(&app).expect("sprite image");
    assert_ne!(second, first);
}

#[test]
fn test_old_hud_texture_is_released_one_frame_later() {
    let mut app = test_app();
    app.update();
    app.world_mut().resource_mut::<HudView>().remaining_bots = 1;
    app.update();
    let pending = app
        .world()
        .resource::<HudRender>()
        .pending_removal
        .clone()
        .expect("the previous texture is kept");
    assert!(
        app.world()
            .resource::<Assets<Image>>()
            .get(&pending)
            .is_some(),
        "the sprite still references the previous texture"
    );
    app.world_mut().resource_mut::<HudView>().remaining_bots = 2;
    app.update();
    assert!(
        app.world()
            .resource::<Assets<Image>>()
            .get(&pending)
            .is_none(),
        "the previous texture is released after the sprite switch"
    );
}

fn pixel_at(canvas: &PixelCanvas, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * canvas.width() + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&canvas.pixels()[index..index + 4]);
    pixel
}

fn painted(canvas: &PixelCanvas) -> usize {
    canvas
        .pixels()
        .chunks(4)
        .filter(|pixel| pixel[3] != 0)
        .count()
}

fn view() -> HudView {
    HudView {
        hud_visible: true,
        remaining_bots: 3,
        lives: vec![2, 1],
        autopilot: vec![false, true],
        can_borrow_life: vec![true, false],
        ..HudView::default()
    }
}

fn blink_view() -> HudView {
    HudView {
        hud_visible: true,
        can_borrow_life: vec![true],
        ..HudView::default()
    }
}

#[test]
fn test_blink_starts_per_widget() {
    let mut clocks = BlinkClocks::default();
    let mut view = blink_view();
    assert!(clocks.state(&view, 0.0).borrow_life[0]);
    assert!(!clocks.state(&view, 500.0).borrow_life[0]);
    view.can_borrow_life = vec![true, true];
    let state = clocks.state(&view, 600.0);
    assert!(
        !state.borrow_life[0],
        "the first widget keeps its own clock"
    );
    assert!(state.borrow_life[1], "the second widget starts at 600 ms");
    view.can_borrow_life = vec![false, true];
    assert!(clocks.state(&view, 1000.0).borrow_life[0]);
}

#[test]
fn test_hidden_hud_is_blank() {
    let canvas = render_hud(&HudView::default(), BlinkState::ALL_VISIBLE);
    assert_eq!(canvas.width(), 256);
    assert_eq!(canvas.height(), 240);
    assert_eq!(painted(&canvas), 0);
}

#[test]
fn test_hud_column_origin() {
    let mut canvas = PixelCanvas::new(256, 240);
    draw_hud_content(&mut canvas, &view());
    assert_eq!(pixel_at(&canvas, 232 + 4, 24 + 1), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 0, 0), [0, 0, 0, 0]);
}

#[test]
fn test_bot_icons_use_two_columns() {
    let mut canvas = PixelCanvas::new(256, 240);
    draw_hud_content(&mut canvas, &view());
    assert_eq!(pixel_at(&canvas, 232 + 4, 24 + 1), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 240 + 4, 24 + 1), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 232 + 4, 32 + 1), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 240 + 4, 32 + 1), [0, 0, 0, 0]);
}

#[test]
fn test_player_rows_and_labels() {
    let mut canvas = PixelCanvas::new(256, 240);
    draw_hud_content(&mut canvas, &view());
    let row0 = (24 + 96) as u32;
    let row1 = row0 + 16;
    assert_eq!(pixel_at(&canvas, 232 + 2, row0), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 233, row0 + 9), [0x9c, 0x4a, 0x00, 255]);
    assert_eq!(pixel_at(&canvas, 232 + 2, row1), [0, 0, 0, 255]);
}

#[test]
fn test_autopilot_label_shows_cpu() {
    let mut canvas = PixelCanvas::new(256, 240);
    draw_hud_content(&mut canvas, &view());
    let row1 = (24 + 96 + 16) as u32;
    assert_eq!(pixel_at(&canvas, 234, row1), [0, 0, 0, 255]);
    let red = (240..248)
        .flat_map(|x| (row1 + 3..row1 + 7).map(move |y| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x, y) == [0xdb, 0x2b, 0x00, 255]);
    assert!(red);
}

#[test]
fn test_gameover_text_rises() {
    let mut low = PixelCanvas::new(256, 240);
    draw_gameover(&mut low, 0.0);
    let mut high = PixelCanvas::new(256, 240);
    draw_gameover(&mut high, 1.0);
    let top = |canvas: &PixelCanvas| {
        (0..240u32).find(|y| (0..256u32).any(|x| pixel_at(canvas, x, *y)[3] != 0))
    };
    assert_eq!(top(&low), Some(208));
    assert_eq!(top(&high), Some(112));
}

#[test]
fn test_curtain_closes_symmetrically() {
    let mut half = PixelCanvas::new(256, 240);
    draw_curtain(&mut half, 0.5, "12");
    assert_eq!(pixel_at(&half, 16, 16), [0x75, 0x75, 0x75, 255]);
    assert_eq!(pixel_at(&half, 16, 16 + 51), [0x75, 0x75, 0x75, 255]);
    assert_eq!(pixel_at(&half, 16, 16 + 52), [0, 0, 0, 0]);
    assert_eq!(pixel_at(&half, 16, 16 + 208 - 53), [0, 0, 0, 0]);
    assert_eq!(pixel_at(&half, 16, 16 + 208 - 52), [0x75, 0x75, 0x75, 255]);

    let mut full = PixelCanvas::new(256, 240);
    draw_curtain(&mut full, 1.0, "12");
    assert_eq!(pixel_at(&full, 16, 16), [0x75, 0x75, 0x75, 255]);
    assert_eq!(pixel_at(&full, 16 + 207, 16 + 207), [0x75, 0x75, 0x75, 255]);
}

#[test]
fn test_press_any_key_blinks() {
    let view = HudView {
        awaiting_key: true,
        ..HudView::default()
    };
    let on = render_hud(&view, BlinkState::ALL_VISIBLE);
    let off = render_hud(&view, BlinkState::default());
    assert!(painted(&on) > 0);
    assert_eq!(painted(&off), 0);
    let top = (0..240u32).find(|y| (0..256u32).any(|x| pixel_at(&on, x, *y)[3] != 0));
    assert_eq!(top, Some(128));
}

#[test]
fn test_borrow_hint_blinks_at_spawn() {
    let view = HudView {
        hud_visible: true,
        can_borrow_life: vec![true, false],
        ..HudView::default()
    };
    let on = render_hud(&view, BlinkState::ALL_VISIBLE);
    let off = render_hud(&view, BlinkState::default());
    assert!(painted(&on) > 0);
    assert_eq!(painted(&off), 0);
    for y in 0..240u32 {
        for x in 0..256u32 {
            if pixel_at(&on, x, y)[3] == 0 {
                continue;
            }
            let press = (78..=97).contains(&(x as i32)) && (211..=214).contains(&(y as i32));
            let fire = (80..=95).contains(&(x as i32)) && (217..=220).contains(&(y as i32));
            assert!(press || fire, "stray pixel at {x},{y}");
        }
    }
}
