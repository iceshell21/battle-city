//! Title screen model: menu choices, navigation, score line and the options
//! shortcut rule.

use bc_core::constants::BLOCK_SIZE;
use bc_core::systems::input::KeyCode;
use bevy::prelude::*;

use crate::input::Bindings;
use crate::render::atlas::{MissingTexture, SpriteAtlas};
use crate::render::draw::PixelCanvas;
use crate::render::terrain::brick_shape;
use crate::render::text::{draw_text, draw_text_half};
use crate::screens::route::{LobbyView, Route};
use crate::store::{format_score, UiStore};

/// One title menu choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Choice {
    /// One player, normal stages.
    SinglePlayer,
    /// Two players.
    MultiPlayers,
    /// LAN battle, only with a reachable LAN service.
    Lan,
    /// Stage list.
    StageList,
    /// Sprite gallery.
    Gallery,
}

impl Choice {
    /// Label shown in the menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::SinglePlayer => "1 player",
            Self::MultiPlayers => "2 players",
            Self::Lan => "lan battle",
            Self::StageList => "stage list",
            Self::Gallery => "gallery",
        }
    }

    /// Route activated by this choice.
    pub fn route(self) -> Route {
        match self {
            Self::SinglePlayer => Route::ChooseStage {
                stage_name: None,
                multi: false,
            },
            Self::MultiPlayers => Route::ChooseStage {
                stage_name: None,
                multi: true,
            },
            Self::Lan => Route::Lobby {
                view: LobbyView::List,
            },
            Self::StageList => Route::StageList {
                tab: None,
                page: None,
            },
            Self::Gallery => Route::Gallery { tab: None },
        }
    }
}

/// Choices of the normal title menu.
pub const CHOICES: [Choice; 4] = [
    Choice::SinglePlayer,
    Choice::MultiPlayers,
    Choice::StageList,
    Choice::Gallery,
];

/// Choices when the LAN entry is available.
pub const LAN_CHOICES: [Choice; 5] = [
    Choice::SinglePlayer,
    Choice::MultiPlayers,
    Choice::Lan,
    Choice::StageList,
    Choice::Gallery,
];

/// Height of one menu row in pixels.
pub const ROW_HEIGHT: f64 = 16.0;

/// Reduced row height when the LAN entry is shown.
pub const LAN_ROW_HEIGHT: f64 = 12.8;

/// Menu key of the title screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    /// Move the selection up, wrapping.
    Up,
    /// Move the selection down, wrapping.
    Down,
    /// Activate the selection.
    Confirm,
}

/// Title menu selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleMenu {
    choices: Vec<Choice>,
    selected: usize,
}

impl Default for TitleMenu {
    fn default() -> Self {
        Self::new(false)
    }
}

impl TitleMenu {
    /// Creates the menu, with the LAN choice only when available.
    pub fn new(lan: bool) -> Self {
        Self {
            choices: if lan {
                LAN_CHOICES.to_vec()
            } else {
                CHOICES.to_vec()
            },
            selected: 0,
        }
    }

    /// Choices in display order.
    pub fn choices(&self) -> &[Choice] {
        &self.choices
    }

    /// Index of the selected choice.
    pub fn index(&self) -> usize {
        self.selected
    }

    /// Selected choice.
    pub fn selected(&self) -> Choice {
        self.choices[self.selected]
    }

    /// Height of one menu row in pixels.
    pub fn row_height(&self) -> f64 {
        if self.choices.contains(&Choice::Lan) {
            LAN_ROW_HEIGHT
        } else {
            ROW_HEIGHT
        }
    }

    /// Makes the LAN entry available, keeping the selected choice.
    ///
    /// The selection identity is the choice value, so the cursor follows it to
    /// its new index.
    pub fn enable_lan(&mut self) {
        if self.choices.contains(&Choice::Lan) {
            return;
        }
        let selected = self.selected();
        self.choices = LAN_CHOICES.to_vec();
        self.selected = self
            .choices
            .iter()
            .position(|choice| *choice == selected)
            .unwrap_or(0);
    }

    /// Selects a choice by value (mouse hover); unknown values are ignored.
    pub fn select(&mut self, choice: Choice) {
        if let Some(index) = self
            .choices
            .iter()
            .position(|candidate| *candidate == choice)
        {
            self.selected = index;
        }
    }

    /// Applies one menu key; confirm returns the route of the selection.
    pub fn handle(&mut self, key: MenuKey) -> Option<Route> {
        match key {
            MenuKey::Down => {
                self.selected = (self.selected + 1) % self.choices.len();
                None
            }
            MenuKey::Up => {
                self.selected = (self.selected + self.choices.len() - 1) % self.choices.len();
                None
            }
            MenuKey::Confirm => Some(self.selected().route()),
        }
    }
}

/// Score line at the top of the title screen.
///
/// `Ⅰ-<score> HI-<hi>` plus ` Ⅱ-<score>` when the last game had two scores.
pub fn score_line(store: &UiStore) -> String {
    let scores = store
        .last_game
        .as_ref()
        .map(|game| game.result.scores.as_slice())
        .unwrap_or(&[]);
    let first = scores.first().copied().unwrap_or(0);
    let mut content = format!(
        "Ⅰ-{} HI-{}",
        format_score(first),
        format_score(store.hi_score)
    );
    if let Some(second) = scores.get(1) {
        content.push_str(&format!(" Ⅱ-{}", format_score(*second)));
    }
    content
}

/// Draws the score line at its screen position, one block in and 1.5 down.
pub fn draw_score_line(canvas: &mut PixelCanvas, store: &UiStore) {
    draw_text(
        canvas,
        &score_line(store),
        BLOCK_SIZE as i32,
        BLOCK_SIZE as i32 + BLOCK_SIZE as i32 / 2,
        Color::WHITE,
    );
}

/// Whether the `O` options shortcut is free: no player binds that key.
pub fn options_shortcut_allowed(bindings: &Bindings, o: KeyCode) -> bool {
    !bindings
        .players
        .iter()
        .any(|control| control.all_codes().contains(&o))
}

/// Logical screen size of the title.
const SCREEN: (u32, u32) = (256, 240);

/// Scale of the brick logo text.
const LOGO_SCALE: i32 = 4;

/// Gray used for secondary labels.
const GRAY_TEXT: Color = Color::srgb_u8(0x99, 0x99, 0x99);

/// The 8x8 options gear, `#` being a filled pixel.
const GEAR: [&str; 8] = [
    "...##...", ".######.", ".######.", "###..###", "###..###", ".######.", ".######.", "...##...",
];

/// Visual state of the title screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleView {
    /// Menu selection.
    pub menu: TitleMenu,
    /// Whether the LAN entry is available.
    pub lan: bool,
}

impl Default for TitleView {
    fn default() -> Self {
        Self::new(false)
    }
}

impl TitleView {
    /// Creates the view, including the LAN entry when available.
    pub fn new(lan: bool) -> Self {
        Self {
            menu: TitleMenu::new(lan),
            lan,
        }
    }
}

/// Draws the 8x8 gear.
fn draw_gear(canvas: &mut PixelCanvas, x: i32, y: i32) {
    for (row, line) in GEAR.iter().enumerate() {
        for (col, character) in line.chars().enumerate() {
            if character == '#' {
                canvas.pixel(
                    x + col as i32,
                    y + row as i32,
                    Color::srgb_u8(0xcc, 0xcc, 0xcc),
                );
            }
        }
    }
}

/// Draws text scaled four times and filled with the brick pattern.
///
/// The pattern is the same alternating 4x4 brick sprite as the battlefield, so
/// the logo reads as a brick wall.
pub fn draw_brick_text(
    canvas: &mut PixelCanvas,
    atlas: &SpriteAtlas,
    content: &str,
    x: i32,
    y: i32,
) -> Result<(), MissingTexture> {
    let width = content.chars().count() as u32 * 8;
    let mut mask = PixelCanvas::new(width, 8);
    draw_text(&mut mask, content, 0, 0, Color::WHITE);
    let mut scaled = PixelCanvas::new(width * LOGO_SCALE as u32, 8 * LOGO_SCALE as u32);
    scaled.blit_upscaled(&mask, 0, 0, LOGO_SCALE as u32);
    for py in 0..scaled.height() {
        for px in 0..scaled.width() {
            if scaled.pixel_at(px, py)[3] == 0 {
                continue;
            }
            let key = if brick_shape((py / 4) as usize, (px / 4) as usize) {
                "brick/true"
            } else {
                "brick/false"
            };
            let pixel = atlas.canvas(key)?.pixel_at(px % 4, py % 4);
            if pixel[3] == 0 {
                continue;
            }
            canvas.pixel(
                x + px as i32,
                y + py as i32,
                Color::srgba_u8(pixel[0], pixel[1], pixel[2], pixel[3]),
            );
        }
    }
    Ok(())
}

/// Renders the reusable title content: score line, brick logo, menu with the
/// tank cursor and the copyright lines.
pub fn render_title_content(
    view: &TitleView,
    store: &UiStore,
    atlas: &SpriteAtlas,
) -> Result<PixelCanvas, MissingTexture> {
    let mut canvas = PixelCanvas::new(SCREEN.0, SCREEN.1);
    canvas.rect(0, 0, SCREEN.0, SCREEN.1, Color::BLACK);
    draw_score_line(&mut canvas, store);
    draw_brick_text(&mut canvas, atlas, "battle", 24, 48)?;
    draw_brick_text(&mut canvas, atlas, "city", 60, 88)?;
    let row = view.menu.row_height();
    for (index, choice) in view.menu.choices().iter().enumerate() {
        let y = 8 * BLOCK_SIZE as i32 + (index as f64 * row).round() as i32;
        draw_text(
            &mut canvas,
            choice.label(),
            5 * BLOCK_SIZE as i32 + 8,
            y,
            Color::WHITE,
        );
    }
    let cursor_y = 124 + (view.menu.index() as f64 * row).round() as i32;
    if let Ok(tank) = atlas.canvas("tank/player/basic/yellow/0") {
        canvas.blit_rotated(tank, 4 * BLOCK_SIZE as i32, cursor_y, 1);
    }
    draw_text(
        &mut canvas,
        "© 1980 1985 NAMCO LTD.",
        2 * BLOCK_SIZE as i32,
        200,
        Color::WHITE,
    );
    draw_text(
        &mut canvas,
        "ALL RIGHTS RESERVED",
        3 * BLOCK_SIZE as i32,
        216,
        Color::WHITE,
    );
    Ok(canvas)
}

/// Renders the whole title screen: content plus the version label, the gear
/// and the help button.
pub fn render_title(
    view: &TitleView,
    store: &UiStore,
    atlas: &SpriteAtlas,
) -> Result<PixelCanvas, MissingTexture> {
    let mut canvas = render_title_content(view, store, atlas)?;
    let version = format!("v{}", env!("CARGO_PKG_VERSION"));
    draw_text_half(&mut canvas, &version, 8, 232, GRAY_TEXT);
    draw_gear(&mut canvas, 224, 228);
    draw_text(&mut canvas, "?", 240, 228, Color::WHITE);
    Ok(canvas)
}

#[cfg(test)]
#[path = "../../tests/unit/title.rs"]
mod tests;
