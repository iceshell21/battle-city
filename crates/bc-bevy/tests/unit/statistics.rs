use super::*;

#[test]
fn test_player_title() {
    assert_eq!(player_title("Ⅰ", false), "Ⅰ-PLAYER");
    assert_eq!(player_title("Ⅱ", true), "Ⅱ-CPU");
}

#[test]
fn test_total() {
    assert_eq!(total(&[1, 2, 3, 4]), 10);
    assert_eq!(total(&[-1, 0, 0, 0]), -1);
    assert_eq!(total(&[0, 0, 0, 0]), 0);
}

#[test]
fn test_points_padding() {
    assert_eq!(left_pts(3, 0), " 300");
    assert_eq!(right_pts(3, 0), "300 ");
    assert_eq!(left_pts(1, 1), " 200");
    assert_eq!(left_pts(-1, 0), "    ");
    assert_eq!(right_pts(-1, 0), "    ");
}

#[test]
fn test_count_padding() {
    assert_eq!(left_count(2), " 2");
    assert_eq!(right_count(2), "2 ");
    assert_eq!(left_count(-1), "  ");
    assert_eq!(right_count(-1), "  ");
    assert_eq!(left_count(12), "12");
}

#[test]
fn test_rows() {
    assert_eq!(left_row(1, 1), " 200 PTS  1");
    assert_eq!(right_row(1, 1), "→ 1  PTS 200 ");
    assert_eq!(left_row(-1, 0), "     PTS   ");
    assert_eq!(right_row(-1, 0), "→    PTS     ");
}

#[test]
fn test_total_text() {
    assert_eq!(total_text(5, false, false), "  ");
    assert_eq!(total_text(5, false, true), "  ");
    assert_eq!(total_text(5, true, false), " 5");
    assert_eq!(total_text(5, true, true), "5 ");
    assert_eq!(total_text(12, true, false), "12");
}

#[test]
fn test_score_text() {
    assert_eq!(score_text(42, true), "      42");
    assert_eq!(score_text(42, false), "42");
}

fn solid(width: u32, height: u32, color: Color) -> PixelCanvas {
    let mut canvas = PixelCanvas::new(width, height);
    canvas.rect(0, 0, width, height, color);
    canvas
}

fn icon_atlas() -> SpriteAtlas {
    let mut canvases = std::collections::BTreeMap::new();
    for level in ["basic", "fast", "power", "armor"] {
        canvases.insert(
            format!("tank/bot/{level}/silver/0"),
            solid(16, 16, Color::WHITE),
        );
    }
    SpriteAtlas::from_canvases(canvases)
}

fn pixel_at(canvas: &PixelCanvas, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * canvas.width() + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&canvas.pixels()[index..index + 4]);
    pixel
}

#[test]
fn test_renders_statistics() {
    let view = StatisticsView {
        stage_name: String::from("3"),
        hi_score: 20000,
        scores: vec![1234, 56],
        counts: vec![[1, 0, -1, 0], [0, 2, 0, -1]],
        autopilot: vec![false, true],
        show_total: false,
    };
    let canvas = render_statistics(&view, &icon_atlas()).expect("render");
    assert_eq!(canvas.width(), 256);
    assert_eq!(canvas.height(), 240);
    assert_eq!(pixel_at(&canvas, 0, 0), [0, 0, 0, 255], "opaque background");
    assert_eq!(pixel_at(&canvas, 255, 239), [0, 0, 0, 255]);
    assert_eq!(pixel_at(&canvas, 26, 64), [0xe4, 0x44, 0x37, 0xff]);
    assert_eq!(pixel_at(&canvas, 178, 64), [0xe4, 0x44, 0x37, 0xff]);
    assert_eq!(pixel_at(&canvas, 60, 80), [0xfe, 0xac, 0x4e, 0xff]);
    assert_eq!(pixel_at(&canvas, 128, 99), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 104, 189), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&canvas, 50, 196), [255, 255, 255, 255]);
}
