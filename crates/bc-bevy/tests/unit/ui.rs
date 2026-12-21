use super::*;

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

#[test]
fn test_pointer_to_logical() {
    assert_eq!(Pointer::logical(Vec2::new(100.0, 60.0)), (50, 30));
    assert_eq!(Pointer::logical(Vec2::ZERO), (0, 0));
    assert_eq!(Pointer::logical(Vec2::new(511.0, 479.0)), (256, 240));
}

#[test]
fn test_pointer_lifecycle() {
    let mut pointer = Pointer::default();
    assert!(!pointer.is_inside());
    pointer.apply(PointerEvent::Down(Vec2::new(20.0, 20.0)));
    assert!(pointer.is_inside());
    assert!(pointer.is_down());
    assert_eq!(pointer.position(), (10, 10));
    pointer.apply(PointerEvent::Move(Vec2::new(40.0, 30.0)));
    assert_eq!(pointer.position(), (20, 15));
    pointer.apply(PointerEvent::Up(Vec2::new(40.0, 30.0)));
    assert!(!pointer.is_down());
    assert!(pointer.just_released());
    pointer.end_frame();
    assert!(!pointer.just_released());
    pointer.apply(PointerEvent::Leave);
    assert!(!pointer.is_inside());
}

#[test]
fn test_hit_area_contains_and_expands() {
    let area = HitArea::new(10, 20, 4, 4);
    assert!(area.contains((10, 20)));
    assert!(area.contains((13, 23)));
    assert!(!area.contains((14, 23)));
    assert!(!area.contains((9, 20)));
    assert_eq!(area.expanded(2, 1), HitArea::new(8, 19, 8, 6));
}

#[test]
fn test_area_button_geometry() {
    let button = AreaButton::new(10, 20, 30, 8);
    assert_eq!(button.hit_area(), HitArea::new(8, 19, 34, 10));
    let mut custom = AreaButton::new(0, 0, 8, 8);
    custom.spread_x = 0;
    custom.spread_y = 0;
    assert_eq!(custom.hit_area(), HitArea::new(0, 0, 8, 8));
}

#[test]
fn test_area_button_hover_outline() {
    let button = AreaButton::new(10, 10, 10, 10);
    let mut plain = PixelCanvas::new(40, 40);
    draw_area_button(&mut plain, &button, false);
    assert_eq!(painted(&plain), 0);
    let mut hovered = PixelCanvas::new(40, 40);
    draw_area_button(&mut hovered, &button, true);
    assert_eq!(pixel_at(&hovered, 8, 9), [0xe9, 0x1e, 0x63, 0xff]);
    assert_eq!(pixel_at(&hovered, 21, 20), [0xe9, 0x1e, 0x63, 0xff]);
}

#[test]
fn test_focus_frame_is_inset() {
    let mut canvas = PixelCanvas::new(40, 40);
    draw_focus_frame(&mut canvas, HitArea::new(10, 10, 20, 20));
    assert_eq!(pixel_at(&canvas, 11, 11), [0x9e, 0xd0, 0x46, 0xff]);
    assert_eq!(pixel_at(&canvas, 12, 11), [0x9e, 0xd0, 0x46, 0xff]);
    assert_eq!(pixel_at(&canvas, 13, 11), [0, 0, 0, 0], "dash gap");
    assert_eq!(pixel_at(&canvas, 10, 10), [0, 0, 0, 0], "inset by one");
}

#[test]
fn test_hint_defaults() {
    let hint = HintText::default();
    assert_eq!((hint.x, hint.y), (8, 232));
    let mut canvas = PixelCanvas::new(256, 240);
    hint.draw(&mut canvas, "type stage name  enter done");
    let top = (0..240u32).find(|y| (0..256u32).any(|x| pixel_at(&canvas, x, *y)[3] != 0));
    assert_eq!(top, Some(232));
}

#[test]
fn test_text_button_hit_rect() {
    let button = TextButton::new("play", 64, 76);
    assert_eq!(button.hit_rect(), HitArea::new(60, 74, 40, 12));
}

#[test]
fn test_text_button_states() {
    let mut button = TextButton::new("resume", 64, 76);
    assert_eq!(button.state(), TextButtonState::Normal);
    button.focused = true;
    assert_eq!(button.state(), TextButtonState::Hover);
    button.focused = false;
    button.hovered = true;
    assert_eq!(button.state(), TextButtonState::Hover);
    button.selected = true;
    assert_eq!(button.state(), TextButtonState::Active);
    button.selected = false;
    button.pressed = true;
    assert_eq!(button.state(), TextButtonState::Active);
    button.pressed = false;
    button.disabled = true;
    assert_eq!(button.state(), TextButtonState::Disabled);
}

#[test]
fn test_text_button_pointer_actions() {
    let mut button = TextButton::new("resume", 64, 76);
    let mut pointer = Pointer::default();
    pointer.apply(PointerEvent::Move(Vec2::new(130.0, 160.0)));
    assert_eq!(button.update(&pointer), Some(TextButtonAction::Hover));
    assert_eq!(button.update(&pointer), None);
    pointer.apply(PointerEvent::Down(Vec2::new(130.0, 160.0)));
    assert_eq!(button.update(&pointer), None);
    pointer.apply(PointerEvent::Up(Vec2::new(130.0, 160.0)));
    assert_eq!(button.update(&pointer), Some(TextButtonAction::Click));
}

#[test]
fn test_text_button_disabled_keeps_hover() {
    let mut button = TextButton::new("play", 64, 76);
    button.disabled = true;
    let mut pointer = Pointer::default();
    pointer.apply(PointerEvent::Move(Vec2::new(130.0, 160.0)));
    assert_eq!(button.update(&pointer), Some(TextButtonAction::Hover));
    pointer.apply(PointerEvent::Up(Vec2::new(130.0, 160.0)));
    assert_eq!(
        button.update(&pointer),
        None,
        "disabled buttons do not click"
    );
}

#[test]
fn test_text_input_focus_and_keys() {
    let mut input = TextInput::new(10, 10, 3);
    assert!(!input.consumes_keys());
    assert_eq!(input.handle_key(TextKey::Char('a')), None);
    assert_eq!(input.focus(), TextInputAction::FocusChanged(true));
    assert!(input.consumes_keys());
    assert_eq!(
        input.handle_key(TextKey::Char('a')),
        Some(TextInputAction::Changed(String::from("a")))
    );
    assert_eq!(
        input.handle_key(TextKey::Char('b')),
        Some(TextInputAction::Changed(String::from("ab")))
    );
    assert_eq!(
        input.handle_key(TextKey::Char('c')),
        Some(TextInputAction::Changed(String::from("abc")))
    );
    assert_eq!(input.handle_key(TextKey::Char('d')), None, "truncated");
    assert_eq!(input.handle_key(TextKey::Char('я')), None, "unsupported");
    assert_eq!(
        input.handle_key(TextKey::Backspace),
        Some(TextInputAction::Changed(String::from("ab")))
    );
    assert_eq!(
        input.handle_key(TextKey::Enter),
        Some(TextInputAction::FocusChanged(false))
    );
    assert!(!input.focused);
}

#[test]
fn test_text_input_visuals() {
    let mut input = TextInput::new(10, 10, 4);
    input.value = String::from("ab");
    input.focused = true;
    let mut canvas = PixelCanvas::new(64, 32);
    input.draw(&mut canvas);
    assert_eq!(pixel_at(&canvas, 8, 8), [0xe9, 0x1e, 0x63, 51]);
    assert_eq!(pixel_at(&canvas, 26, 8), [0xfe, 0xac, 0x4e, 255]);

    let mut blurred = PixelCanvas::new(64, 32);
    input.focused = false;
    input.draw(&mut blurred);
    assert_eq!(pixel_at(&blurred, 26, 8), [0xe9, 0x1e, 0x63, 51]);
}

#[test]
fn test_popup_api() {
    let mut state = PopupState::default();
    assert!(!state.is_open());
    state.alert("saved");
    assert!(state.is_open());
    let popup = state.popup().expect("open popup");
    assert_eq!(popup.kind(), PopupKind::Alert);
    assert_eq!(popup.message(), "saved");
    state.confirm("delete?");
    let popup = state.popup().expect("open popup");
    assert_eq!(popup.kind(), PopupKind::Confirm);
    assert_eq!(popup.focus(), PopupFocus::No, "no is focused first");
}

#[test]
fn test_popup_key_handling() {
    let mut state = PopupState::default();
    state.alert("saved");
    assert_eq!(state.handle_key(PopupKey::Up), None);
    assert!(state.is_open(), "other keys are swallowed");
    assert_eq!(state.handle_key(PopupKey::Confirm), Some(PopupResult::Ok));
    assert!(!state.is_open());

    state.confirm("delete?");
    assert_eq!(state.handle_key(PopupKey::Right), None);
    assert_eq!(state.popup().expect("open").focus(), PopupFocus::Yes);
    assert_eq!(state.handle_key(PopupKey::Confirm), Some(PopupResult::Yes));

    state.confirm("delete?");
    assert_eq!(state.handle_key(PopupKey::Left), None);
    assert_eq!(state.popup().expect("open").focus(), PopupFocus::Yes);
    assert_eq!(state.handle_key(PopupKey::Back), Some(PopupResult::Cancel));
    assert!(!state.is_open());
}

#[test]
fn test_popup_buttons_layout() {
    assert_eq!(POPUP_PANEL, HitArea::new(32, 64, 192, 64));
    assert_eq!(ok_button().hit_rect(), HitArea::new(188, 106, 24, 12));
    assert_eq!(no_button().hit_rect(), HitArea::new(156, 102, 24, 12));
    assert_eq!(yes_button().hit_rect(), HitArea::new(180, 102, 32, 12));
}

#[test]
fn test_popup_click() {
    let mut state = PopupState::default();
    state.alert("saved");
    assert_eq!(state.handle_click(10, 10), None);
    assert!(state.is_open());
    assert_eq!(state.handle_click(190, 110), Some(PopupResult::Ok));
    assert!(!state.is_open());

    state.confirm("delete?");
    assert_eq!(state.handle_click(160, 104), Some(PopupResult::No));
    state.confirm("delete?");
    assert_eq!(state.handle_click(184, 104), Some(PopupResult::Yes));
}

#[test]
fn test_popup_draw() {
    let mut canvas = PixelCanvas::new(256, 240);
    Popup::alert("saved").draw(&mut canvas);
    assert_eq!(pixel_at(&canvas, 32, 64), [0xe9, 0x1e, 0x63, 0xff]);
    assert_eq!(pixel_at(&canvas, 31, 64), [0, 0, 0, 0]);
    let dark = (72..80)
        .flat_map(|y| (40..60).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x as u32, y as u32) == [0x33, 0x33, 0x33, 0xff]);
    assert!(dark, "the message is dark on the pink panel");
}

#[test]
fn test_popup_message_wraps() {
    let mut canvas = PixelCanvas::new(256, 240);
    Popup::confirm("1234567890123456789012345").draw(&mut canvas);
    let painted = |from: u32, to: u32| {
        (from..to)
            .flat_map(|y| (0..256u32).map(move |x| (x, y)))
            .any(|(x, y)| pixel_at(&canvas, x, y) == [0x33, 0x33, 0x33, 0xff])
    };
    assert!(painted(72, 80), "first line");
    assert!(painted(84, 92), "second line");
}

fn test_atlas() -> SpriteAtlas {
    let mut canvases = std::collections::BTreeMap::new();
    let solid = |canvases: &mut std::collections::BTreeMap<String, PixelCanvas>,
                 key: &str,
                 size: u32,
                 color: Color| {
        let mut canvas = PixelCanvas::new(size, size);
        canvas.rect(0, 0, size, size, color);
        canvases.insert(String::from(key), canvas);
    };
    solid(&mut canvases, "brick/true", 4, Color::WHITE);
    solid(&mut canvases, "brick/false", 4, Color::srgb(1.0, 0.0, 0.0));
    solid(&mut canvases, "steel", 8, Color::WHITE);
    solid(&mut canvases, "river/0", 8, Color::WHITE);
    solid(&mut canvases, "snow", 8, Color::WHITE);
    solid(&mut canvases, "forest", 8, Color::WHITE);
    solid(&mut canvases, "eagle/initial", 16, Color::WHITE);
    SpriteAtlas::from_canvases(canvases)
}

#[test]
fn test_canvas_cache_reuses_by_id() {
    let mut cache = CanvasCache::default();
    assert!(cache.is_empty());
    let first = cache
        .get_or_paint("a", || {
            let mut canvas = PixelCanvas::new(1, 1);
            canvas.rect(0, 0, 1, 1, Color::WHITE);
            canvas
        })
        .clone();
    let second = cache.get_or_paint("a", || PixelCanvas::new(2, 2)).clone();
    assert_eq!(first, second, "the id wins over a different paint function");
    assert_eq!(cache.len(), 1);
    assert!(cache.contains("a"));
    cache.insert("b", PixelCanvas::new(3, 3));
    assert_eq!(cache.get("b").expect("b").width(), 3);
    cache.clear();
    assert!(cache.is_empty());
}

#[test]
fn test_editor_grid_fades_and_highlights() {
    let mut plain = PixelCanvas::new(256, 240);
    draw_editor_grid(&mut plain, None);
    assert_eq!(pixel_at(&plain, 16, 0), [0x46, 0x82, 0xb4, 77]);
    assert_eq!(pixel_at(&plain, 15, 0), [0, 0, 0, 0]);
    assert_eq!(pixel_at(&plain, 16, 1), [0x46, 0x82, 0xb4, 77]);
    assert_eq!(pixel_at(&plain, 16, 2), [0, 0, 0, 0], "dash gap");

    let mut hovered = PixelCanvas::new(256, 240);
    draw_editor_grid(&mut hovered, Some(0));
    assert_eq!(pixel_at(&hovered, 16, 0), [0x46, 0x82, 0xb4, 255]);
    assert_eq!(pixel_at(&hovered, 32, 0), [0x46, 0x82, 0xb4, 77]);
    assert_eq!(pixel_at(&hovered, 0, 16), [0x46, 0x82, 0xb4, 255]);
}

#[test]
fn test_terrain_icons() {
    let atlas = test_atlas();
    let brick = terrain_icon("brick", &atlas).expect("brick");
    assert_eq!((brick.width(), brick.height()), (8, 8));
    assert_eq!(brick.pixel_at(0, 0), [255, 255, 255, 255]);
    assert_eq!(brick.pixel_at(4, 0), [255, 0, 0, 255]);
    let steel = terrain_icon("steel", &atlas).expect("steel");
    assert_eq!((steel.width(), steel.height()), (8, 8));
    let eagle = terrain_icon("eagle", &atlas).expect("eagle");
    assert_eq!((eagle.width(), eagle.height()), (16, 16));
    for name in TERRAIN_ICONS {
        assert!(terrain_icon(name, &atlas).is_ok(), "{name}");
    }
    assert!(terrain_icon("unknown", &atlas).is_err());
}

#[test]
fn test_terrain_icon_cache_and_opacity() {
    let atlas = test_atlas();
    let mut cache = CanvasCache::default();
    let mut canvas = PixelCanvas::new(32, 32);
    draw_terrain_icon(&mut canvas, &mut cache, &atlas, "brick", 0, 0, 1.0).expect("icon");
    assert_eq!(pixel_at(&canvas, 0, 0), [255, 255, 255, 255]);
    assert!(cache.contains("terrain/brick"));
    let mut faded = PixelCanvas::new(32, 32);
    draw_terrain_icon(&mut faded, &mut cache, &atlas, "brick", 4, 4, 0.3).expect("icon");
    assert_eq!(pixel_at(&faded, 4, 4), [255, 255, 255, 77]);
}

fn pointer_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_message::<CursorMoved>();
    app.add_message::<CursorLeft>();
    app.insert_resource(ButtonInput::<MouseButton>::default());
    app.add_plugins(UiPlugin);
    app
}

#[test]
fn test_pointer_plugin_tracks_events() {
    let mut app = pointer_app();
    app.world_mut().write_message(CursorMoved {
        window: Entity::PLACEHOLDER,
        position: Vec2::new(40.0, 20.0),
        delta: Some(Vec2::ZERO),
    });
    app.update();
    assert_eq!(
        app.world().resource::<ScreenPointer>().pointer.position(),
        (20, 10)
    );

    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    assert!(app.world().resource::<ScreenPointer>().pointer.is_down());
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();

    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .release(MouseButton::Left);
    app.update();
    assert!(app
        .world()
        .resource::<ScreenPointer>()
        .pointer
        .just_released());
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();

    app.world_mut().write_message(CursorLeft {
        window: Entity::PLACEHOLDER,
    });
    app.update();
    assert!(!app.world().resource::<ScreenPointer>().pointer.is_inside());
}

#[test]
fn test_blink_clock_toggles() {
    let mut clock = BlinkClock::default();
    assert!(clock.visible());
    clock.advance(499.0);
    assert!(clock.visible());
    clock.advance(1.0);
    assert!(!clock.visible());
    clock.advance(500.0);
    assert!(clock.visible());
    clock.reset();
    assert!(clock.visible());
    assert_eq!(clock.elapsed(), 0.0);
}
