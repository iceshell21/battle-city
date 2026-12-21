//! Editor screen rendering: map view, config view, tools column, hex adjuster
//! and the bottom menu.

use bc_core::map::parse_stage_map;
use bc_core::types::{MapItemType, TankColor, TankLevel, TankSide};
use bevy::prelude::*;

use crate::render::atlas::{MissingTexture, SpriteAtlas};
use crate::render::draw::PixelCanvas;
use crate::render::preview::render_stage_preview;
use crate::render::tank::TankIcon;
use crate::render::text::{draw_text, draw_text_half};
use crate::render::ui::{draw_editor_grid, draw_focus_frame, terrain_icon, HitArea, TextButton};

use super::{
    quadrant_offset, tool_y, Editor, Focus, ShapeTarget, MENU_ITEMS, MENU_X, MENU_Y, QUADRANTS,
    TOOLS_X,
};

/// Background of the editor screen.
const BACKGROUND: Color = Color::srgb_u8(0x33, 0x33, 0x33);
/// Gray of the editor labels.
const LABEL: Color = Color::srgb_u8(0xcc, 0xcc, 0xcc);
/// Pink of the brush cursor and highlights.
const PINK: Color = Color::srgb_u8(0xe9, 0x1e, 0x63);

/// Draws a text button with its state.
fn draw_button(
    canvas: &mut PixelCanvas,
    label: &str,
    x: i32,
    y: i32,
    disabled: bool,
    focused: bool,
    selected: bool,
) {
    let mut button = TextButton::new(label, x, y);
    button.disabled = disabled;
    button.focused = focused;
    button.selected = selected;
    button.draw(canvas);
}

/// Draws one hex-masked terrain icon: four quadrants at full or faded opacity.
fn draw_hex_icon(
    canvas: &mut PixelCanvas,
    atlas: &SpriteAtlas,
    name: &str,
    x: i32,
    y: i32,
    hex: u8,
) -> Result<(), MissingTexture> {
    for bit in QUADRANTS {
        let (dx, dy) = quadrant_offset(bit);
        let icon = terrain_icon(name, atlas)?;
        let opacity = if hex & bit != 0 { 1.0 } else { 0.3 };
        canvas.blit_with_opacity(&icon, x + dx, y + dy, opacity);
    }
    Ok(())
}

/// Draws the tools column of the map view.
fn draw_tools(
    canvas: &mut PixelCanvas,
    editor: &Editor,
    atlas: &SpriteAtlas,
    focus: Focus,
) -> Result<(), MissingTexture> {
    canvas.rect(TOOLS_X, 0, 48, 208, BACKGROUND);
    let cursor_y = 4 + tool_y(editor.item_type);
    draw_text(canvas, "→", TOOLS_X + 4, cursor_y, PINK);

    let icon_x = TOOLS_X + 16;
    for (index, tool) in super::TOOLS.iter().enumerate() {
        let y = super::TOOL_Y[index];
        match tool {
            MapItemType::Empty => {
                canvas.rect(icon_x, y, 16, 16, Color::BLACK);
            }
            MapItemType::Brick => {
                draw_hex_icon(canvas, atlas, "brick", icon_x, y, editor.brick_hex)?
            }
            MapItemType::Steel => {
                draw_hex_icon(canvas, atlas, "steel", icon_x, y, editor.steel_hex)?
            }
            MapItemType::River | MapItemType::Snow | MapItemType::Forest | MapItemType::Eagle => {
                let name = match tool {
                    MapItemType::River => "river",
                    MapItemType::Snow => "snow",
                    MapItemType::Forest => "forest",
                    _ => "eagle",
                };
                let icon = terrain_icon(name, atlas)?;
                canvas.blit(&icon, icon_x, y);
            }
        }
    }
    if let Focus::Tools { tool } = focus {
        draw_focus_frame(canvas, HitArea::new(TOOLS_X, tool_y(tool) - 2, 48, 20));
    }
    if editor.item_type == MapItemType::Brick || editor.item_type == MapItemType::Steel {
        draw_hex_adjust(canvas, editor, focus);
    }
    Ok(())
}

/// Draws the quadrant adjuster and the `f` restore button of the active brush.
fn draw_hex_adjust(canvas: &mut PixelCanvas, editor: &Editor, focus: Focus) {
    let y = tool_y(editor.item_type);
    let shape = match focus {
        Focus::Shape { target } => Some(target),
        _ => None,
    };
    for bit in QUADRANTS {
        let (dx, dy) = quadrant_offset(bit);
        let area = HitArea::new(TOOLS_X + 16 + dx, y + dy, 8, 8);
        if shape == Some(ShapeTarget::Quadrant(bit)) {
            draw_focus_frame(canvas, area);
        }
    }
    draw_button(
        canvas,
        "f",
        TOOLS_X + 36,
        y + 4,
        false,
        shape == Some(ShapeTarget::Fill),
        false,
    );
}

/// Draws the map view.
fn draw_map_view(
    canvas: &mut PixelCanvas,
    editor: &Editor,
    atlas: &SpriteAtlas,
    focus: Focus,
) -> Result<(), MissingTexture> {
    let raw = editor.raw();
    if let Ok(terrain) = parse_stage_map(&raw.map) {
        if let Ok(preview) = render_stage_preview(&terrain, atlas) {
            canvas.blit(&preview, 0, 0);
        }
    }
    let grid = match focus {
        Focus::Map { t } => Some(t),
        _ => editor.hovered,
    };
    draw_editor_grid(canvas, grid);
    if let Focus::Map { t } = focus {
        draw_focus_frame(
            canvas,
            HitArea::new((t % 13) as i32 * 16, (t / 13) as i32 * 16, 16, 16),
        );
    }
    draw_tools(canvas, editor, atlas, focus)?;
    Ok(())
}

/// Draws the config view.
fn draw_config_view(canvas: &mut PixelCanvas, editor: &Editor, focus: Focus) {
    draw_editor_grid(canvas, editor.hovered);
    let field = match focus {
        Focus::Config { field } => Some(field),
        _ => None,
    };

    draw_text(canvas, "name:", 56, 16, LABEL);
    editor.name_input.draw(canvas);
    if field == Some(0) && !editor.editing_name {
        draw_focus_frame(canvas, HitArea::new(100, 12, 104, 16));
    }

    draw_text(canvas, "difficulty:", 8, 40, LABEL);
    draw_button(
        canvas,
        "-",
        100,
        40,
        editor.stage.difficulty <= 1,
        false,
        false,
    );
    draw_text(canvas, &editor.stage.difficulty.to_string(), 116, 40, LABEL);
    draw_button(
        canvas,
        "+",
        132,
        40,
        editor.stage.difficulty >= 4,
        false,
        false,
    );
    if field == Some(1) {
        draw_focus_frame(canvas, HitArea::new(96, 36, 48, 16));
    }

    draw_text(canvas, "bots:", 32, 64, LABEL);
    for (index, group) in editor.stage.bots.iter().enumerate() {
        let row = 64 + 24 * index as i32;
        let level = TankLevel::ALL
            .iter()
            .position(|candidate| *candidate == group.tank_level)
            .unwrap_or(0);
        draw_button(canvas, "←", 100, row + 4, level == 0, false, false);
        TankIcon {
            side: TankSide::Bot,
            level: group.tank_level,
            color: TankColor::Silver,
            direction: bc_core::types::Direction::Up,
            shape: 0,
        }
        .draw(canvas, 112, row);
        draw_button(
            canvas,
            "→",
            132,
            row + 4,
            level == TankLevel::ALL.len() - 1,
            false,
            false,
        );
        draw_button(canvas, "-", 156, row + 4, group.count == 0, false, false);
        draw_text(canvas, &format!("{:02}", group.count), 168, row + 4, LABEL);
        draw_button(canvas, "+", 188, row + 4, group.count >= 99, false, false);
        if field == Some(2 + 2 * index) {
            draw_focus_frame(canvas, HitArea::new(96, row - 2, 48, 20));
        } else if field == Some(3 + 2 * index) {
            draw_focus_frame(canvas, HitArea::new(152, row - 2, 48, 20));
        }
    }
    draw_text(canvas, "total:", 100, 160, LABEL);
    draw_text(
        canvas,
        &format!("{:02}", editor.stage.total_bots()),
        168,
        160,
        LABEL,
    );
}

/// Draws the bottom menu row.
fn draw_menu(canvas: &mut PixelCanvas, editor: &Editor, focus: Focus) {
    let index = match focus {
        Focus::Menu { index } => Some(index),
        _ => None,
    };
    for (i, item) in MENU_ITEMS.iter().enumerate() {
        let selected = (*item == "map" && editor.view == crate::screens::route::EditorView::Map)
            || (*item == "config" && editor.view == crate::screens::route::EditorView::Config);
        draw_button(
            canvas,
            item,
            MENU_X[i],
            MENU_Y,
            false,
            index == Some(i),
            selected,
        );
    }
}

/// Renders the whole editor screen.
pub fn render_editor(editor: &Editor, atlas: &SpriteAtlas) -> Result<PixelCanvas, MissingTexture> {
    let mut canvas = PixelCanvas::new(256, 240);
    canvas.rect(0, 0, 256, 240, BACKGROUND);
    let focus = editor.normalized_focus();
    match editor.view {
        crate::screens::route::EditorView::Map => draw_map_view(&mut canvas, editor, atlas, focus)?,
        crate::screens::route::EditorView::Config => draw_config_view(&mut canvas, editor, focus),
    }
    draw_menu(&mut canvas, editor, focus);
    if editor.editing_name {
        draw_text_half(
            &mut canvas,
            "type stage name  enter done",
            8,
            232,
            crate::render::ui::GRAY_TEXT,
        );
    } else {
        draw_text(&mut canvas, "?", 240, 228, Color::WHITE);
    }
    editor.popup.draw(&mut canvas);
    if editor.help.is_open() {
        crate::screens::title::draw_help_overlay(&mut canvas, &editor.help_sections());
    }
    bevy::log::debug!(view = ?editor.view, "editor rendered");
    Ok(canvas)
}

#[cfg(test)]
#[path = "../../../tests/unit/editor/render.rs"]
mod tests;
