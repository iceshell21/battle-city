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
fn test_options_shortcut_allowed() {
    let o = KeyCode::new(77);
    let bindings = Bindings::default();
    assert!(options_shortcut_allowed(&bindings, o));
    let mut bound = Bindings::default();
    bound.set(0, Action::Fire, o);
    assert!(!options_shortcut_allowed(&bound, o));
}
