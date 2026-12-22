use super::*;
use crate::store::GameResult;

fn last(cleared: bool) -> LastGame {
    LastGame {
        result: GameResult {
            stage_name: String::from("3"),
            scores: vec![500, 300],
            cleared,
            autopilot: vec![false, true],
        },
        new_hi_score: true,
    }
}

#[test]
fn test_confirm_routes() {
    assert_eq!(
        key_route(GameOverKey::Back, &last(false), false),
        Route::Title
    );
    assert_eq!(
        key_route(GameOverKey::Confirm, &last(false), true),
        Route::ChooseStage {
            stage_name: Some(String::from("3")),
            multi: true
        }
    );
    assert_eq!(
        key_route(GameOverKey::Confirm, &last(true), false),
        Route::Title
    );
}

#[test]
fn test_title_lines() {
    assert_eq!(title_lines(false), vec!["game", "over"]);
    assert_eq!(title_lines(true), vec!["congratulations"]);
}

#[test]
fn test_subtitle_and_hint() {
    assert_eq!(subtitle(false, "3"), "stage 3");
    assert_eq!(subtitle(true, "3"), "all stages cleared");
    assert_eq!(hint(false), "press R to restart");
    assert_eq!(hint(true), "press R to title");
}

#[test]
fn test_centers_text() {
    assert_eq!(center_x("game", 1.0), 112);
    assert_eq!(center_x("congratulations", 0.5), 98);
}

#[test]
fn test_score_lines() {
    let lines = score_lines(&[500, 30], &[false, true], 20000);
    assert_eq!(
        lines,
        vec![
            ScoreLine {
                text: String::from("Ⅰp-   500"),
                cpu: false
            },
            ScoreLine {
                text: String::from("Ⅱp-    30"),
                cpu: true
            },
            ScoreLine {
                text: String::from("HI- 20000"),
                cpu: false
            },
        ]
    );
    assert_eq!(cpu_x(16, &lines[0].text), 16 + 10 * 8);
}

#[test]
fn test_blink_and_position() {
    assert!(!new_hi_score_visible(false, 0.0));
    assert!(new_hi_score_visible(true, 0.0));
    assert!(new_hi_score_visible(true, 499.0));
    assert!(!new_hi_score_visible(true, 500.0));
    assert!(new_hi_score_visible(true, 1000.0));
    assert_eq!(new_hi_score_y(3), 136 + 36 + 4);
}

fn render_atlas() -> SpriteAtlas {
    let mut canvases = std::collections::BTreeMap::new();
    let mut brick = |key: &str, color: Color| {
        let mut canvas = PixelCanvas::new(4, 4);
        canvas.rect(0, 0, 4, 4, color);
        canvases.insert(String::from(key), canvas);
    };
    brick("brick/true", Color::WHITE);
    brick("brick/false", Color::srgb(1.0, 0.0, 0.0));
    SpriteAtlas::from_canvases(canvases)
}

fn pixel_at(canvas: &PixelCanvas, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * canvas.width() + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&canvas.pixels()[index..index + 4]);
    pixel
}

fn any_color(canvas: &PixelCanvas, x0: u32, y0: u32, x1: u32, y1: u32, color: [u8; 4]) -> bool {
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(canvas, x, y) == color)
}

#[test]
fn test_render_gameover_lost() {
    let canvas = render_gameover(&last(false), 20000, 0.0, &render_atlas()).expect("render");
    assert_eq!(canvas.width(), 256);
    assert_eq!(canvas.height(), 240);
    assert_eq!(pixel_at(&canvas, 0, 0), [0, 0, 0, 255]);
    let brick = (24..96u32)
        .flat_map(|y| (64..192u32).map(move |x| (x, y)))
        .any(|(x, y)| {
            pixel_at(&canvas, x, y)[3] == 255 && pixel_at(&canvas, x, y) != [0, 0, 0, 255]
        });
    assert!(brick, "the GAME OVER title is brick-filled");
    assert!(any_color(
        &canvas,
        0,
        112,
        256,
        120,
        [0x99, 0x99, 0x99, 0xff]
    ));
    assert!(any_color(&canvas, 0, 136, 256, 144, [255, 255, 255, 255]));
    assert!(any_color(
        &canvas,
        0,
        148,
        256,
        156,
        [0xdb, 0x2b, 0x00, 0xff]
    ));
    assert!(any_color(
        &canvas,
        0,
        176,
        256,
        184,
        [0xdb, 0x2b, 0x00, 0xff]
    ));
    assert!(any_color(
        &canvas,
        0,
        208,
        256,
        212,
        [0x9e, 0xd0, 0x46, 0xff]
    ));
}

#[test]
fn test_render_gameover_cleared() {
    let canvas = render_gameover(&last(true), 30000, 0.0, &render_atlas()).expect("render");
    assert!(any_color(
        &canvas,
        0,
        112,
        256,
        120,
        [0x99, 0x99, 0x99, 0xff]
    ));
    let title = (64..80u32)
        .flat_map(|y| (8..140u32).map(move |x| (x, y)))
        .any(|(x, y)| {
            pixel_at(&canvas, x, y)[3] == 255 && pixel_at(&canvas, x, y) != [0, 0, 0, 255]
        });
    assert!(title, "CONGRATULATIONS is drawn at half the scale");
}

#[test]
fn test_new_hi_score_blinks() {
    let shown = render_gameover(&last(false), 20000, 0.0, &render_atlas()).expect("render");
    let hidden = render_gameover(&last(false), 20000, 500.0, &render_atlas()).expect("render");
    assert!(any_color(
        &shown,
        0,
        176,
        256,
        184,
        [0xdb, 0x2b, 0x00, 0xff]
    ));
    assert!(!any_color(
        &hidden,
        0,
        176,
        256,
        184,
        [0xdb, 0x2b, 0x00, 0xff]
    ));
}
