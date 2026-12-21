use super::*;
use crate::input::{PLAYER_1_CONTROLS, PLAYER_2_CONTROLS};
use crate::screens::route::EditorView;

fn editor(view: EditorView) -> Editor {
    Editor::new(view, None, vec![PLAYER_1_CONTROLS, PLAYER_2_CONTROLS]).expect("editor")
}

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
    SpriteAtlas::from_canvases(canvases)
}

#[test]
fn test_renders_map_view() {
    let mut editor = editor(EditorView::Map);
    editor.item_type = MapItemType::Brick;
    let canvas = render_editor(&editor, &atlas()).expect("render");
    assert_eq!(canvas.width(), 256);
    assert_eq!(canvas.height(), 240);
    assert_eq!(pixel_at(&canvas, 250, 230), [0x33, 0x33, 0x33, 255]);
    assert_eq!(pixel_at(&canvas, 97, 97), [0x9e, 0xd0, 0x46, 0xff]);
    let pink = (212..228)
        .flat_map(|x| (44..52).map(move |y| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x, y) == [0xe9, 0x1e, 0x63, 0xff]);
    assert!(pink, "the brush cursor is pink");
}

#[test]
fn test_renders_config_view() {
    let editor = editor(EditorView::Config);
    let canvas = render_editor(&editor, &atlas()).expect("render");
    assert_eq!(pixel_at(&canvas, 101, 13), [0x9e, 0xd0, 0x46, 0xff]);
    assert_eq!(pixel_at(&canvas, 5, 215), [0xe9, 0x1e, 0x63, 0xff]);
}

#[test]
fn test_renders_hex_adjust_focus() {
    let mut editor = editor(EditorView::Map);
    editor.item_type = MapItemType::Brick;
    editor.focus = Focus::Shape {
        target: ShapeTarget::Quadrant(2),
    };
    let canvas = render_editor(&editor, &atlas()).expect("render");
    assert_eq!(pixel_at(&canvas, 233, 41), [0x9e, 0xd0, 0x46, 0xff]);
}

#[test]
fn test_renders_help_overlay() {
    let mut editor = editor(EditorView::Map);
    editor.help.show();
    let canvas = render_editor(&editor, &atlas()).expect("render");
    assert_eq!(pixel_at(&canvas, 36, 58), [255, 255, 255, 255]);
}

#[test]
fn test_renders_popup() {
    let mut editor = editor(EditorView::Map);
    editor.popup.alert("hi");
    let canvas = render_editor(&editor, &atlas()).expect("render");
    assert_eq!(pixel_at(&canvas, 32, 64), [0xe9, 0x1e, 0x63, 0xff]);
}
