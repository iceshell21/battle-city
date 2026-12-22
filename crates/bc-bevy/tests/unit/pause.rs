use super::*;
use crate::input::{PLAYER_1_CONTROLS, PLAYER_2_CONTROLS};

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
fn test_pause_items_in_order() {
    let labels: Vec<&str> = PauseItem::ALL.iter().map(|item| item.label()).collect();
    assert_eq!(
        labels,
        vec!["resume", "restart stage", "stage select", "title"]
    );
}

#[test]
fn test_menu_wraps() {
    let mut menu = PauseMenu::new();
    assert_eq!(menu.selected(), PauseItem::Resume);
    menu.move_up();
    assert_eq!(menu.selected(), PauseItem::Title);
    menu.move_down();
    assert_eq!(menu.selected(), PauseItem::Resume);
    menu.hover(2);
    assert_eq!(menu.selected(), PauseItem::StageSelect);
    menu.hover(9);
    assert_eq!(menu.selected(), PauseItem::StageSelect);
}

#[test]
fn test_menu_key_resolution() {
    let controls = [PLAYER_1_CONTROLS, PLAYER_2_CONTROLS];
    assert_eq!(menu_key(PhysicalKey::ArrowUp, &controls), Some(MenuKey::Up));
    assert_eq!(
        menu_key(PhysicalKey::Enter, &controls),
        Some(MenuKey::Confirm)
    );
    assert_eq!(
        menu_key(PhysicalKey::Escape, &controls),
        Some(MenuKey::Back)
    );
    assert_eq!(menu_key(PhysicalKey::KeyW, &controls), Some(MenuKey::Up));
    assert_eq!(menu_key(PhysicalKey::KeyS, &controls), Some(MenuKey::Down));
    assert_eq!(
        menu_key(PhysicalKey::KeyJ, &controls),
        Some(MenuKey::Confirm)
    );
    assert_eq!(menu_key(PhysicalKey::KeyA, &controls), Some(MenuKey::Left));
    assert_eq!(menu_key(PhysicalKey::KeyD, &controls), Some(MenuKey::Right));
    assert_eq!(
        menu_key(PhysicalKey::Slash, &controls),
        Some(MenuKey::Confirm)
    );
}

#[test]
fn test_menu_key_fire_precedence() {
    let mut control = PLAYER_1_CONTROLS;
    control.up = control.fire;
    let key = crate::input::physical_key(control.fire).expect("bound key");
    assert_eq!(menu_key(key, &[control]), Some(MenuKey::Confirm));
}

#[test]
fn test_direction_label() {
    assert_eq!(direction_label(&PLAYER_1_CONTROLS), "wasd");
    assert_eq!(direction_label(&PLAYER_2_CONTROLS), "↑←↓→");
    let odd = PlayerControls::new(
        KeyCode::new(999),
        KeyCode::new(1),
        KeyCode::new(2),
        KeyCode::new(3),
        KeyCode::new(4),
    );
    assert_eq!(direction_label(&odd), "#999 s w a");
}

#[test]
fn test_control_legend_lines() {
    assert_eq!(control_line(0, 0, &PLAYER_1_CONTROLS), "Ⅰ move wasd fire j");
    assert_eq!(control_line(0, 1, &PLAYER_2_CONTROLS), "Ⅱ move ↑←↓→ fire /");
    assert_eq!(control_line(1, 0, &PLAYER_1_CONTROLS), "Ⅱ move wasd fire j");
}

#[test]
fn test_pause_box_metrics() {
    assert_eq!(center_x("pause"), 100);
    assert_eq!(controls_y(4), 132);
    assert_eq!(hint_y(4, 1), 148);
    assert_eq!(box_height(4, 1), 116);
    assert_eq!(notice_height(), 44);
}

#[test]
fn test_item_hit_area() {
    assert_eq!(item_hit(0, "resume"), (60, 74, 56, 12));
    let (x, y, width, height) = item_hit(1, "restart stage");
    assert_eq!((x, y, width, height), (60, 86, 112, 12));
}

#[test]
fn test_renders_pause_menu() {
    let view = PauseMenuView {
        index: 1,
        items: PauseItem::ALL.iter().map(|item| item.label()).collect(),
        legend: vec![String::from("Ⅰ move wasd fire j")],
    };
    let canvas = render_pause_menu(&view);
    assert_eq!(canvas.width(), 256);
    assert_eq!(canvas.height(), 240);
    assert_eq!(pixel_at(&canvas, 32, 48), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 33, 49), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 32, 48 + 115), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 223, 48 + 115), [255, 255, 255, 255]);
    assert!(painted(&canvas) > 0);
    let red = (0..240u32)
        .flat_map(|y| (0..256u32).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x, y) == [0xdb, 0x2b, 0x00, 255]);
    assert!(red, "the pause title is red");
}

#[test]
fn test_pause_notice_layout() {
    let canvas = render_pause_notice("waiting for host");
    assert_eq!(pixel_at(&canvas, 32, 48), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 33, 49), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 32, 48 + 43), [255, 255, 255, 255]);
    let gray = (76..84u32)
        .flat_map(|y| (0..256u32).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x, y) == [0x99, 0x99, 0x99, 255]);
    assert!(gray, "the notice text is gray");
}
