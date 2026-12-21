use super::*;
use crate::input::Action;
use crate::store::GameResult;

fn store_with_scores(scores: &[u32]) -> UiStore {
    let mut store = UiStore::default();
    store.finish_game(GameResult {
        stage_name: String::from("1"),
        scores: scores.to_vec(),
        cleared: false,
        autopilot: vec![false],
    });
    store
}

#[test]
fn test_choices_and_labels() {
    assert_eq!(
        CHOICES
            .iter()
            .map(|choice| choice.label())
            .collect::<Vec<_>>(),
        vec!["1 player", "2 players", "stage list", "gallery"]
    );
    assert_eq!(
        LAN_CHOICES
            .iter()
            .map(|choice| choice.label())
            .collect::<Vec<_>>(),
        vec![
            "1 player",
            "2 players",
            "lan battle",
            "stage list",
            "gallery"
        ]
    );
}

#[test]
fn test_choice_routes() {
    assert_eq!(
        Choice::SinglePlayer.route(),
        Route::ChooseStage {
            stage_name: None,
            multi: false
        }
    );
    assert_eq!(
        Choice::MultiPlayers.route(),
        Route::ChooseStage {
            stage_name: None,
            multi: true
        }
    );
    assert_eq!(
        Choice::Lan.route(),
        Route::Lobby {
            view: LobbyView::List
        }
    );
    assert_eq!(
        Choice::StageList.route(),
        Route::StageList {
            tab: None,
            page: None
        }
    );
    assert_eq!(Choice::Gallery.route(), Route::Gallery { tab: None });
}

#[test]
fn test_menu_wraps() {
    let mut menu = TitleMenu::new(false);
    assert_eq!(menu.selected(), Choice::SinglePlayer);
    menu.handle(MenuKey::Up);
    assert_eq!(menu.selected(), Choice::Gallery);
    menu.handle(MenuKey::Down);
    assert_eq!(menu.selected(), Choice::SinglePlayer);
    for _ in 0..4 {
        menu.handle(MenuKey::Down);
    }
    assert_eq!(menu.selected(), Choice::SinglePlayer);
}

#[test]
fn test_menu_confirm_returns_route() {
    let mut menu = TitleMenu::new(false);
    menu.handle(MenuKey::Down);
    assert_eq!(
        menu.handle(MenuKey::Confirm),
        Some(Route::ChooseStage {
            stage_name: None,
            multi: true
        })
    );
    assert!(menu.handle(MenuKey::Up).is_none());
}

#[test]
fn test_lan_insertion_keeps_selection() {
    let mut menu = TitleMenu::new(false);
    menu.select(Choice::StageList);
    assert_eq!(menu.index(), 2);
    menu.enable_lan();
    assert_eq!(menu.selected(), Choice::StageList);
    assert_eq!(menu.index(), 3);
    assert_eq!(menu.row_height(), LAN_ROW_HEIGHT);
    menu.enable_lan();
    assert_eq!(menu.choices().len(), 5);
}

#[test]
fn test_select_by_value_ignores_unknown() {
    let mut menu = TitleMenu::new(false);
    menu.select(Choice::Gallery);
    assert_eq!(menu.selected(), Choice::Gallery);
    menu.select(Choice::Lan);
    assert_eq!(menu.selected(), Choice::Gallery);
}

#[test]
fn test_row_height() {
    assert_eq!(TitleMenu::new(false).row_height(), ROW_HEIGHT);
    assert_eq!(TitleMenu::new(true).row_height(), LAN_ROW_HEIGHT);
}

#[test]
fn test_score_line_without_last_game() {
    let store = UiStore::default();
    assert_eq!(score_line(&store), "Ⅰ-    00 HI- 20000");
}

#[test]
fn test_score_line_with_last_game() {
    let store = store_with_scores(&[500, 30000]);
    assert_eq!(score_line(&store), "Ⅰ-   500 HI- 30000 Ⅱ- 30000");
    let single = store_with_scores(&[500]);
    assert_eq!(score_line(&single), "Ⅰ-   500 HI- 20000");
}

#[test]
fn test_draws_score_line_at_screen_position() {
    let store = UiStore::default();
    let mut canvas = PixelCanvas::new(256, 240);
    draw_score_line(&mut canvas, &store);
    let top = (0..240u32).find(|y| (0..256u32).any(|x| pixel_at(&canvas, x, *y)[3] != 0));
    assert_eq!(top, Some(24));
    let left = (0..256u32).find(|x| (0..240u32).any(|y| pixel_at(&canvas, *x, y)[3] != 0));
    assert_eq!(left, Some(18));
    let line = score_line(&store);
    let right = (0..256u32)
        .rev()
        .find(|x| (0..240u32).any(|y| pixel_at(&canvas, *x, y)[3] != 0));
    assert!(right.expect("painted") <= 16 + line.chars().count() as u32 * 8);
}

fn pixel_at(canvas: &PixelCanvas, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * canvas.width() + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&canvas.pixels()[index..index + 4]);
    pixel
}

const BRICK_A: Color = Color::srgb(1.0, 0.0, 0.0);
const BRICK_B: Color = Color::srgb(0.0, 1.0, 0.0);

fn solid(width: u32, height: u32, color: Color) -> PixelCanvas {
    let mut canvas = PixelCanvas::new(width, height);
    canvas.rect(0, 0, width, height, color);
    canvas
}

fn visual_atlas() -> SpriteAtlas {
    let mut canvases = std::collections::BTreeMap::new();
    canvases.insert(String::from("brick/true"), solid(4, 4, BRICK_A));
    canvases.insert(String::from("brick/false"), solid(4, 4, BRICK_B));
    let mut tank = PixelCanvas::new(16, 16);
    tank.pixel(0, 0, Color::WHITE);
    canvases.insert(String::from("tank/player/basic/yellow/0"), tank);
    SpriteAtlas::from_canvases(canvases)
}

fn rgba(color: Color) -> [u8; 4] {
    color.to_srgba().to_u8_array()
}

#[test]
fn test_renders_title_content() {
    let canvas = render_title_content(&TitleView::default(), &UiStore::default(), &visual_atlas())
        .expect("render");
    assert_eq!(canvas.width(), 256);
    assert_eq!(canvas.height(), 240);
    assert_eq!(pixel_at(&canvas, 0, 0), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 18, 24), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 92, 128), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 34, 200), [255, 255, 255, 255]);
}

#[test]
fn test_logo_uses_checkerboard_brick_pattern() {
    let canvas = render_title_content(&TitleView::default(), &UiStore::default(), &visual_atlas())
        .expect("render");
    assert_eq!(pixel_at(&canvas, 24 + 4, 48), rgba(BRICK_B));
    assert_eq!(pixel_at(&canvas, 24 + 8, 48), rgba(BRICK_A));
}

#[test]
fn test_renders_title_extras() {
    let canvas =
        render_title(&TitleView::default(), &UiStore::default(), &visual_atlas()).expect("render");
    assert_eq!(pixel_at(&canvas, 224 + 3, 228), [0xcc, 0xcc, 0xcc, 0xff]);
    assert_eq!(pixel_at(&canvas, 242, 228), [255, 255, 255, 255]);
    let version_painted = (232..236)
        .flat_map(|y| (8..44).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x, y)[3] != 0);
    assert!(version_painted);
}

#[test]
fn test_cursor_follows_selection() {
    let mut view = TitleView::default();
    let store = UiStore::default();
    let canvas = render_title_content(&view, &store, &visual_atlas()).expect("render");
    assert_eq!(pixel_at(&canvas, 64 + 15, 124), [255, 255, 255, 255]);

    view.menu.select(Choice::Gallery);
    let canvas = render_title_content(&view, &store, &visual_atlas()).expect("render");
    assert_eq!(
        pixel_at(&canvas, 64 + 15, 124 + 3 * 16),
        [255, 255, 255, 255]
    );
    assert_eq!(pixel_at(&canvas, 64 + 15, 124), [0, 0, 0, 255]);
}

#[test]
fn test_brick_text_requires_brick_sprites() {
    let mut canvas = PixelCanvas::new(64, 32);
    let error =
        draw_brick_text(&mut canvas, &SpriteAtlas::default(), "a", 0, 0).expect_err("empty atlas");
    assert!(error.to_string().contains("brick"));
}

#[test]
fn test_overlay_frame_centers_box() {
    let mut canvas = PixelCanvas::new(256, 240);
    let origin = draw_overlay_frame(&mut canvas, "help", 64, 32);
    assert_eq!(origin, OverlayOrigin { x: 96, y: 106 });
    assert_eq!(pixel_at(&canvas, 80, 78), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 81, 79), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 0, 0), [0, 0, 0, 0]);
}

#[test]
fn test_overlay_title_and_footer() {
    let mut canvas = PixelCanvas::new(256, 240);
    draw_overlay_frame(&mut canvas, "help", 64, 32);
    assert_eq!(pixel_at(&canvas, 113, 86), [0xdb, 0x2b, 0x00, 0xff]);
    assert_eq!(pixel_at(&canvas, 94, 146), [0x99, 0x99, 0x99, 0xff]);
}

#[test]
fn test_help_overlay_lays_out_sections() {
    let mut canvas = PixelCanvas::new(256, 240);
    let columns = vec![vec![HelpSection {
        title: Some("keys"),
        rows: vec![
            HelpRow {
                keys: "up/down",
                action: "select",
            },
            HelpRow {
                keys: "fire",
                action: "confirm",
            },
        ],
    }]];
    draw_help_overlay(&mut canvas, &columns);
    assert_eq!(pixel_at(&canvas, 69, 104), [0x9e, 0xd0, 0x46, 0xff]);
    assert_eq!(pixel_at(&canvas, 69, 116), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 134, 116), [0x99, 0x99, 0x99, 0xff]);
}

#[test]
fn test_gear_hit_area() {
    let (x, y, width, height) = gear_hit_area();
    assert_eq!((x, y, width, height), (223, 227, 10, 10));
    assert!(gear_contains(224, 228));
    assert!(gear_contains(223, 227));
    assert!(!gear_contains(222, 227));
    assert!(!gear_contains(233, 227));
}

#[test]
fn test_version_label_hit_area() {
    let expected_width = format!("v{}", about_version()).chars().count() as i32 * 4 + 4;
    assert_eq!(version_label_hit_area(), (6, 231, expected_width, 6));
    assert!(version_label_contains(6, 231));
    assert!(version_label_contains(6 + expected_width - 1, 236));
    assert!(!version_label_contains(5, 231));
    assert!(!version_label_contains(6, 237));
}

#[test]
fn test_about_content_is_neutral() {
    let content = format!("{ABOUT_FIRST} {ABOUT_BYLINE} {ABOUT_GITHUB} {ABOUT_WELCOME}");
    assert!(!content.to_lowercase().contains("feichao"));
    assert!(!content.contains("battle-city.js.org"));
    assert_eq!(PROJECT_URL, "https://github.com/iceshell21/battle-city");
}

#[test]
fn test_about_version_and_build() {
    assert_eq!(about_version(), env!("CARGO_PKG_VERSION"));
    assert_eq!(
        about_build(),
        option_env!("BC_BUILD_TIME").unwrap_or("unknown")
    );
}

#[test]
fn test_about_box_is_centered() {
    assert_eq!(overlay_box(ABOUT_WIDTH, ABOUT_HEIGHT), (4, 54, 248, 132));
    assert_eq!(about_origin(), (16, 82));
    let (x, y, width, height) = github_hit_area();
    assert_eq!(
        (x, y, width, height),
        (
            16 + text_width(ABOUT_BYLINE) - 4,
            82 + 12 - 2,
            text_width(ABOUT_GITHUB) + 8,
            12
        )
    );
}

#[test]
fn test_draws_about_overlay() {
    let mut canvas = PixelCanvas::new(256, 240);
    draw_about_overlay(&mut canvas);
    let (box_x, box_y, _, box_height) = overlay_box(ABOUT_WIDTH, ABOUT_HEIGHT);
    assert_eq!(
        pixel_at(&canvas, box_x as u32, box_y as u32),
        [255, 255, 255, 255]
    );
    assert_eq!(
        pixel_at(&canvas, box_x as u32 + 1, box_y as u32 + 1),
        [0, 0, 0, 255]
    );
    let red = (box_y + 8..box_y + 16)
        .flat_map(|y| (0..256).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x as u32, y as u32) == [0xdb, 0x2b, 0x00, 0xff]);
    assert!(red, "the about title is red");
    let footer_y = box_y + box_height - 16;
    let gray = (footer_y..footer_y + 8)
        .flat_map(|y| (0..256).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x as u32, y as u32) == [0x99, 0x99, 0x99, 0xff]);
    assert!(gray, "the footer is gray");
    let (gx, gy, width, height) = github_hit_area();
    let green = (gy..gy + height)
        .flat_map(|y| (gx..gx + width).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x as u32, y as u32) == [0x9e, 0xd0, 0x46, 0xff]);
    assert!(green, "the github button is green");
}

#[test]
fn test_about_key_consumption() {
    let controls = [
        crate::input::PLAYER_1_CONTROLS,
        crate::input::PLAYER_2_CONTROLS,
    ];
    let mut about = AboutState::default();
    assert!(!about.handle_key(PhysicalKey::Slash, &controls));
    assert!(about.open());
    assert!(!about.open(), "opening twice is a no-op");
    assert!(about.handle_key(PhysicalKey::ArrowUp, &controls));
    assert!(about.is_open(), "other keys are swallowed, not closing");
    assert!(about.handle_key(PhysicalKey::KeyW, &controls));
    assert!(about.is_open());
    assert!(about.handle_key(PhysicalKey::Slash, &controls));
    assert!(!about.is_open(), "? closes");
    about.open();
    assert!(about.handle_key(PhysicalKey::Escape, &controls));
    assert!(!about.is_open(), "escape closes");
    about.open();
    assert!(about.handle_key(PhysicalKey::Enter, &controls));
    assert!(!about.is_open(), "enter closes");
    about.open();
    assert!(about.handle_key(PhysicalKey::KeyJ, &controls));
    assert!(!about.is_open(), "the fire key closes");
}

#[test]
fn test_about_click_closes() {
    let mut about = AboutState::default();
    assert_eq!(about.handle_click(10, 10), None);
    about.open();
    assert_eq!(about.handle_click(10, 10), Some(AboutClick::Close));
    assert!(!about.is_open());
    about.open();
    let (gx, gy, width, height) = github_hit_area();
    assert_eq!(
        about.handle_click(gx + width / 2, gy + height / 2),
        Some(AboutClick::OpenGithub)
    );
    assert!(!about.is_open());
}

#[test]
fn test_help_button_hit_area() {
    assert_eq!(help_button_hit_area(), (239, 227, 10, 10));
    assert!(help_button_contains(240, 228));
    assert!(help_button_contains(239, 227));
    assert!(!help_button_contains(238, 227));
    assert!(!help_button_contains(249, 227));
}

#[test]
fn test_help_open_close() {
    let controls = [
        crate::input::PLAYER_1_CONTROLS,
        crate::input::PLAYER_2_CONTROLS,
    ];
    let mut help = HelpState::default();
    assert!(help.handle_open_key(PhysicalKey::Slash, true, false));
    assert!(help.is_open());
    assert!(
        !help.handle_open_key(PhysicalKey::Slash, true, false),
        "already open"
    );
    assert!(help.handle_key(PhysicalKey::KeyW, &controls));
    assert!(help.is_open(), "other keys are swallowed");
    assert!(help.handle_key(PhysicalKey::Slash, &controls));
    assert!(!help.is_open(), "? closes");
    help.show();
    assert!(help.handle_key(PhysicalKey::Escape, &controls));
    assert!(!help.is_open(), "escape closes");
    help.show();
    assert!(help.handle_key(PhysicalKey::Enter, &controls));
    assert!(!help.is_open(), "enter closes");
    help.show();
    assert!(help.handle_key(PhysicalKey::KeyJ, &controls));
    assert!(!help.is_open(), "the fire key closes");
    help.show();
    assert!(help.handle_click());
    assert!(!help.is_open(), "a click closes");
    assert!(!help.handle_click());
}

#[test]
fn test_help_disabled() {
    let mut help = HelpState::default();
    assert!(!help.handle_open_key(PhysicalKey::Slash, false, false));
    assert!(!help.is_open());
}

#[test]
fn test_help_not_opened_under_about() {
    let mut help = HelpState::default();
    assert!(!help.handle_open_key(PhysicalKey::Slash, true, true));
    assert!(!help.is_open());
}

#[test]
fn test_options_shortcut_allowed() {
    let o = KeyCode::new(77);
    let bindings = Bindings::default();
    assert!(options_shortcut_allowed(&bindings, o));
    let mut bound = Bindings::default();
    bound.set(0, Action::Fire, o);
    assert!(!options_shortcut_allowed(&bound, o));
}
