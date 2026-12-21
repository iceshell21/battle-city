//! Pause menu model and rendering: items, navigation, control legend and the
//! remote-pause notice.
//!
//! The menu is a screen-space overlay centered on the battlefield: a black box
//! with a white border, the red `pause` title, the selectable items with a
//! cursor, a gray legend of the local players' keys and the `esc resume` hint.
//! Escape itself is handled by the battle screen, so the menu ignores `back`.

use bc_core::systems::input::{KeyCode, PlayerControls};
use bevy::input::keyboard::KeyCode as PhysicalKey;
use bevy::prelude::*;

use crate::input::{key_label, physical_key};
use crate::render::draw::PixelCanvas;
use crate::render::text::draw_text;

/// Left edge of the pause box.
pub const BOX_X: i32 = 32;
/// Top edge of the pause box.
pub const BOX_Y: i32 = 48;
/// Width of the pause box.
pub const BOX_WIDTH: i32 = 192;
/// Y of the first item.
pub const ITEM_Y: i32 = 76;
/// Vertical distance between lines.
pub const LINE_HEIGHT: i32 = 12;
/// Horizontal center of the battlefield.
pub const FIELD_CENTER: i32 = 120;
/// Red of the `pause` title.
const RED: Color = Color::srgb_u8(0xdb, 0x2b, 0x00);
/// Gray of the legend and the hint.
const GRAY: Color = Color::srgb_u8(0x99, 0x99, 0x99);

/// One selectable pause menu entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PauseItem {
    /// Close the menu and resume the battle.
    Resume,
    /// Rebuild the battle at the current stage.
    RestartStage,
    /// Go back to the stage carousel.
    StageSelect,
    /// Return to the title.
    Title,
}

impl PauseItem {
    /// Every item in display order.
    pub const ALL: [Self; 4] = [
        Self::Resume,
        Self::RestartStage,
        Self::StageSelect,
        Self::Title,
    ];

    /// Label shown in the menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Resume => "resume",
            Self::RestartStage => "restart stage",
            Self::StageSelect => "stage select",
            Self::Title => "title",
        }
    }
}

/// Selected entry of the pause menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PauseMenu {
    index: usize,
}

impl PauseMenu {
    /// Creates the menu with the first item selected.
    pub fn new() -> Self {
        Self::default()
    }

    /// Index of the highlighted item.
    pub fn index(&self) -> usize {
        self.index
    }

    /// The highlighted item.
    pub fn selected(&self) -> PauseItem {
        PauseItem::ALL[self.index.min(PauseItem::ALL.len() - 1)]
    }

    /// Moves the highlight down with wrap-around.
    pub fn move_down(&mut self) {
        self.index = (self.index + 1) % PauseItem::ALL.len();
    }

    /// Moves the highlight up with wrap-around.
    pub fn move_up(&mut self) {
        self.index = (self.index + PauseItem::ALL.len() - 1) % PauseItem::ALL.len();
    }

    /// Highlights an item directly, e.g. on mouse hover.
    pub fn hover(&mut self, index: usize) {
        if index < PauseItem::ALL.len() {
            self.index = index;
        }
    }
}

/// Menu key semantics shared by every menu screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    /// Move the focus up.
    Up,
    /// Move the focus down.
    Down,
    /// Move the focus left.
    Left,
    /// Move the focus right.
    Right,
    /// Activate the focused item.
    Confirm,
    /// Leave the screen.
    Back,
}

/// Menu key of a physical key for a set of bound controls.
///
/// Arrow keys always work; Enter confirms and Escape goes back; each player's
/// bound direction keys and fire key are accepted too, so a broken binding of
/// one player cannot trap the menu.
pub fn menu_key(key: PhysicalKey, controls: &[PlayerControls]) -> Option<MenuKey> {
    match key {
        PhysicalKey::ArrowUp => return Some(MenuKey::Up),
        PhysicalKey::ArrowDown => return Some(MenuKey::Down),
        PhysicalKey::ArrowLeft => return Some(MenuKey::Left),
        PhysicalKey::ArrowRight => return Some(MenuKey::Right),
        PhysicalKey::Enter => return Some(MenuKey::Confirm),
        PhysicalKey::Escape => return Some(MenuKey::Back),
        _ => {}
    }
    for control in controls {
        for (code, menu) in [
            (control.up, MenuKey::Up),
            (control.down, MenuKey::Down),
            (control.left, MenuKey::Left),
            (control.right, MenuKey::Right),
            (control.fire, MenuKey::Confirm),
        ] {
            if physical_key(code) == Some(key) {
                return Some(menu);
            }
        }
    }
    None
}

/// X that centers a text line on the battlefield (x = 120).
pub fn center_x(text: &str) -> i32 {
    FIELD_CENTER - text.chars().count() as i32 * 4
}

/// Y of the first control legend line.
pub fn controls_y(item_count: usize) -> i32 {
    ITEM_Y + item_count as i32 * LINE_HEIGHT + 8
}

/// Y of the `esc resume` hint.
pub fn hint_y(item_count: usize, control_count: usize) -> i32 {
    controls_y(item_count) + control_count as i32 * LINE_HEIGHT + 4
}

/// Height of the pause box: from the top edge to the hint plus its margin.
pub fn box_height(item_count: usize, control_count: usize) -> i32 {
    hint_y(item_count, control_count) + 16 - BOX_Y
}

/// Expanded hit rectangle of an item: the text plus a quarter block
/// horizontally and an eighth block vertically.
pub fn item_hit(index: usize, label: &str) -> (i32, i32, i32, i32) {
    let x = 64 - 4;
    let y = ITEM_Y + index as i32 * LINE_HEIGHT - 2;
    let width = label.chars().count() as i32 * 8 + 8;
    (x, y, width, 8 + 4)
}

/// Display name of a bound key.
pub fn bound_key_label(code: KeyCode) -> String {
    match physical_key(code) {
        Some(key) => key_label(key),
        None => format!("#{}", code.raw()),
    }
}

/// Concatenated direction labels in up, left, down, right order.
///
/// Labels are joined without spaces when every one is a single character
/// (`wasd`, `↑←↓→`) and with spaces otherwise.
pub fn direction_label(control: &PlayerControls) -> String {
    let labels: Vec<String> = [control.up, control.left, control.down, control.right]
        .into_iter()
        .map(bound_key_label)
        .collect();
    let separator = if labels.iter().all(|label| label.chars().count() == 1) {
        ""
    } else {
        " "
    };
    labels.join(separator)
}

/// One legend line of a local player, e.g. `Ⅰ move wasd fire j`.
pub fn control_line(first_player: usize, offset: usize, control: &PlayerControls) -> String {
    let numeral = if first_player + offset == 0 {
        "Ⅰ"
    } else {
        "Ⅱ"
    };
    format!(
        "{numeral} move {} fire {}",
        direction_label(control),
        bound_key_label(control.fire)
    )
}

/// Everything the pause overlay needs to draw.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PauseMenuView {
    /// Index of the highlighted item.
    pub index: usize,
    /// Item labels in display order.
    pub items: Vec<&'static str>,
    /// Control legend lines of the local players.
    pub legend: Vec<String>,
}

impl PauseMenuView {
    /// Builds the view of a menu for the local controls.
    ///
    /// `first_player` is the player index of the first control, so a LAN guest
    /// rendering as player two passes 1.
    pub fn new(menu: &PauseMenu, controls: &[PlayerControls], first_player: usize) -> Self {
        Self {
            index: menu.index(),
            items: PauseItem::ALL.iter().map(|item| item.label()).collect(),
            legend: controls
                .iter()
                .enumerate()
                .map(|(offset, control)| control_line(first_player, offset, control))
                .collect(),
        }
    }
}

/// Draws the box outline and the red title.
fn draw_box(canvas: &mut PixelCanvas, height: i32) {
    canvas.rect(BOX_X, BOX_Y, BOX_WIDTH as u32, height as u32, Color::WHITE);
    canvas.rect(
        BOX_X + 1,
        BOX_Y + 1,
        BOX_WIDTH as u32 - 2,
        height as u32 - 2,
        Color::BLACK,
    );
    draw_text(canvas, "pause", center_x("pause"), BOX_Y + 8, RED);
}

/// Renders the pause menu.
pub fn render_pause_menu(view: &PauseMenuView) -> PixelCanvas {
    let mut canvas = PixelCanvas::new(256, 240);
    let height = box_height(view.items.len(), view.legend.len());
    draw_box(&mut canvas, height);
    for (index, label) in view.items.iter().enumerate() {
        draw_text(
            &mut canvas,
            label,
            64,
            ITEM_Y + index as i32 * LINE_HEIGHT,
            Color::WHITE,
        );
    }
    draw_text(
        &mut canvas,
        "→",
        52,
        ITEM_Y + view.index as i32 * LINE_HEIGHT,
        Color::WHITE,
    );
    for (index, line) in view.legend.iter().enumerate() {
        draw_text(
            &mut canvas,
            line,
            center_x(line),
            controls_y(view.items.len()) + index as i32 * LINE_HEIGHT,
            GRAY,
        );
    }
    let hint = "esc resume";
    draw_text(
        &mut canvas,
        hint,
        center_x(hint),
        hint_y(view.items.len(), view.legend.len()),
        GRAY,
    );
    bevy::log::debug!(index = view.index, "pause menu rendered");
    canvas
}

/// Height of the notice box: two lines tall, like an itemless menu.
pub fn notice_height() -> i32 {
    ITEM_Y + 16 - BOX_Y
}

/// Renders the remote-pause notice: an itemless box with one gray line.
pub fn render_pause_notice(text: &str) -> PixelCanvas {
    let mut canvas = PixelCanvas::new(256, 240);
    draw_box(&mut canvas, notice_height());
    draw_text(&mut canvas, text, center_x(text), ITEM_Y, GRAY);
    bevy::log::debug!("pause notice rendered");
    canvas
}

#[cfg(test)]
#[path = "../../tests/unit/pause.rs"]
mod tests;
