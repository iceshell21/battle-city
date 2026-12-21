use super::*;

fn stages() -> Vec<String> {
    vec![String::from("1"), String::from("2"), String::from("3")]
}

#[test]
fn test_carousel_edges() {
    let mut carousel = Carousel::new(0, 3);
    assert_eq!(carousel.previous(), None);
    assert_eq!(carousel.next(), Some(1));
    assert!(!carousel.move_left());
    assert!(carousel.move_right());
    assert_eq!(carousel.index(), 1);

    let mut last = Carousel::new(2, 3);
    assert_eq!(last.next(), None);
    assert!(!last.move_right());
    assert!(last.move_left());
    assert_eq!(last.index(), 1);
}

#[test]
fn test_carousel_clamps() {
    assert_eq!(Carousel::new(9, 3).index(), 2);
    assert_eq!(Carousel::new(0, 0).index(), 0);
    assert_eq!(Carousel::new(0, 0).next(), None);
}

#[test]
fn test_starts_at_named_stage() {
    let screen = ChooseStage::new(stages(), "2", true);
    assert_eq!(screen.current(), Some("2"));
    assert_eq!(screen.carousel().index(), 1);
    assert!(screen.multi());
    assert_eq!(screen.label(), "stage 2");
}

#[test]
fn test_unknown_stage_falls_back_to_first() {
    let screen = ChooseStage::new(stages(), "9", false);
    assert_eq!(screen.current(), Some("1"));
}

#[test]
fn test_moves_replace_history() {
    let mut history = RouteHistory::new(Route::ChooseStage {
        stage_name: Some(String::from("1")),
        multi: false,
    });
    let mut screen = ChooseStage::new(stages(), "1", false);
    let revision = history.revision();
    assert!(screen.move_right(&mut history));
    assert_eq!(history.revision(), revision + 1);
    assert_eq!(
        history.current(),
        Some(&Route::ChooseStage {
            stage_name: Some(String::from("2")),
            multi: false
        })
    );
    assert!(screen.move_left(&mut history));
    assert_eq!(
        history.current(),
        Some(&Route::ChooseStage {
            stage_name: Some(String::from("1")),
            multi: false
        })
    );
    let revision = history.revision();
    assert!(!screen.move_left(&mut history));
    assert_eq!(history.revision(), revision);
}

#[test]
fn test_play_pushes_battle_route() {
    let mut history = RouteHistory::new(Route::ChooseStage {
        stage_name: Some(String::from("2")),
        multi: true,
    });
    let screen = ChooseStage::new(stages(), "2", true);
    screen.play(&mut history);
    assert_eq!(
        history.current(),
        Some(&Route::Battle {
            stage_name: Some(String::from("2")),
            multi: true
        })
    );
}

fn solid(width: u32, height: u32, color: Color) -> PixelCanvas {
    let mut canvas = PixelCanvas::new(width, height);
    canvas.rect(0, 0, width, height, color);
    canvas
}

fn pixel_at(canvas: &PixelCanvas, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * canvas.width() + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&canvas.pixels()[index..index + 4]);
    pixel
}

#[test]
fn test_renders_choose_stage() {
    let screen = ChooseStage::new(stages(), "2", false);
    let previews = vec![None, Some(solid(208, 208, Color::WHITE)), None];
    let canvas = render_choose_stage(&screen, &previews);
    assert_eq!(canvas.width(), 256);
    assert_eq!(canvas.height(), 240);
    assert_eq!(pixel_at(&canvas, 0, 0), [0x33, 0x33, 0x33, 0xff]);
    assert_eq!(pixel_at(&canvas, 11, 8), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 106, 156), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 76, 44), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 12, 70), [0x33, 0x33, 0x33, 0xff]);
}

#[test]
fn test_button_enabled_at_edges() {
    let first = Carousel::new(0, 3);
    assert!(!ChooseButton::Prev.enabled(first));
    assert!(ChooseButton::Next.enabled(first));
    let last = Carousel::new(2, 3);
    assert!(ChooseButton::Prev.enabled(last));
    assert!(!ChooseButton::Next.enabled(last));
    assert!(ChooseButton::Play.enabled(last));
    assert!(ChooseButton::Back.enabled(first));
}

#[test]
fn test_button_colors() {
    let screen = ChooseStage::new(stages(), "1", false);
    let canvas = render_choose_stage(&screen, &[]);
    assert_eq!(pixel_at(&canvas, 41, 192), [0x77, 0x77, 0x77, 0xff]);
    assert_eq!(pixel_at(&canvas, 89, 192), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 137, 192), [0x96, 0xd3, 0x32, 0xff]);
}

#[test]
fn test_button_hit_areas() {
    assert_eq!(button_at(40, 192), Some(ChooseButton::Prev));
    assert_eq!(button_at(37, 191), Some(ChooseButton::Prev));
    assert_eq!(button_at(88, 192), Some(ChooseButton::Next));
    assert_eq!(button_at(0, 0), None);
    assert_eq!(button_at(200, 200), Some(ChooseButton::Back));
    assert_eq!(button_at(200, 180), None);
}

#[test]
fn test_back_replaces_with_title() {
    let mut history = RouteHistory::new(Route::ChooseStage {
        stage_name: Some(String::from("2")),
        multi: false,
    });
    let screen = ChooseStage::new(stages(), "2", false);
    screen.back(&mut history);
    assert_eq!(history.current(), Some(&Route::Title));
}
