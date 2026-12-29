//! Title screen model: menu choices, navigation, score line and the options
//! shortcut rule.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Mutex;

use bc_core::constants::BLOCK_SIZE;
use bc_core::systems::input::{KeyCode, PlayerControls};
use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::{KeyCode as PhysicalKey, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;

use crate::input::{physical_key, Bindings};
use crate::lan::transport::relay_reachable;
use crate::render::atlas::{image_from_canvas, MissingTexture, SharedAtlas, SpriteAtlas};
use crate::render::draw::PixelCanvas;
use crate::render::hud::TitleLayer;
use crate::render::terrain::brick_shape;
use crate::render::text::{draw_text, draw_text_half, text_width};
use crate::render::ui::{ScreenPointer, TextButton};
use crate::render::RenderSet;
use crate::screens::battle::BattleSet;
use crate::screens::route::{LobbyView, Route, RouteHistory};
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

/// Logical code of the `O` key used by the options shortcut rule.
pub const OPTIONS_SHORTCUT_KEY: KeyCode = KeyCode::new(77);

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
pub const GRAY_TEXT: Color = Color::srgb_u8(0x99, 0x99, 0x99);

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
    draw_brick_text_scaled(canvas, atlas, content, x, y, LOGO_SCALE)
}

/// Draws text at an arbitrary scale filled with the checkerboard brick
/// pattern.
pub fn draw_brick_text_scaled(
    canvas: &mut PixelCanvas,
    atlas: &SpriteAtlas,
    content: &str,
    x: i32,
    y: i32,
    scale: i32,
) -> Result<(), MissingTexture> {
    if scale <= 0 {
        return Ok(());
    }
    let width = content.chars().count() as u32 * 8;
    let mut mask = PixelCanvas::new(width, 8);
    draw_text(&mut mask, content, 0, 0, Color::WHITE);
    let mut scaled = PixelCanvas::new(width * scale as u32, 8 * scale as u32);
    scaled.blit_upscaled(&mask, 0, 0, scale as u32);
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
    let version = format!("v{}", about_version());
    draw_text_half(&mut canvas, &version, 8, 232, GRAY_TEXT);
    draw_gear(&mut canvas, 224, 228);
    draw_text(&mut canvas, "?", 240, 228, Color::WHITE);
    Ok(canvas)
}

/// Padding of an overlay box around its content.
const OVERLAY_PADDING: i32 = 12;

/// Footer text of every overlay.
const OVERLAY_FOOTER: &str = "esc close";

/// Line height of help rows.
const HELP_LINE_HEIGHT: i32 = 12;

/// Gap between help sections.
const HELP_SECTION_GAP: i32 = 4;

/// Gap between help columns.
const HELP_COLUMN_GAP: i32 = 16;

/// One help row: keys and their action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelpRow {
    /// Key names.
    pub keys: &'static str,
    /// What the keys do.
    pub action: &'static str,
}

/// One help section with an optional title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpSection {
    /// Optional section title.
    pub title: Option<&'static str>,
    /// Key rows of the section.
    pub rows: Vec<HelpRow>,
}

/// Top-left corner of an overlay's content area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayOrigin {
    /// X in screen pixels.
    pub x: i32,
    /// Y in screen pixels.
    pub y: i32,
}

/// Geometry of an overlay box: top-left corner and size, centered on screen.
///
/// The box holds an 8 px title row, a 20 px gap, the content, an 8 px gap and
/// the 8 px footer row, with 12 px padding on each side.
pub fn overlay_box(width: i32, height: i32) -> (i32, i32, i32, i32) {
    let screen_width = SCREEN.0 as i32;
    let screen_height = SCREEN.1 as i32;
    let box_width = width.max(text_width(OVERLAY_FOOTER)) + 2 * OVERLAY_PADDING;
    let box_height = 8 + 20 + height + 8 + 8 + 8;
    let box_x = ((screen_width - box_width) as f64 / 2.0).round() as i32;
    let box_y = ((screen_height - box_height) as f64 / 2.0).round() as i32;
    (box_x, box_y, box_width, box_height)
}

/// Draws a centered black overlay box with a white border, a red title and
/// the gray footer, and returns where its content starts.
pub fn draw_overlay_frame(
    canvas: &mut PixelCanvas,
    title: &str,
    width: i32,
    height: i32,
) -> OverlayOrigin {
    let screen_width = SCREEN.0 as i32;
    let (box_x, box_y, box_width, box_height) = overlay_box(width, height);

    canvas.rect(
        box_x,
        box_y,
        box_width as u32,
        box_height as u32,
        Color::WHITE,
    );
    canvas.rect(
        box_x + 1,
        box_y + 1,
        (box_width - 2) as u32,
        (box_height - 2) as u32,
        Color::BLACK,
    );
    let centered = |text: &str| screen_width / 2 - text_width(text) / 2;
    draw_text(
        canvas,
        title,
        centered(title),
        box_y + 8,
        Color::srgb_u8(0xdb, 0x2b, 0x00),
    );
    draw_text(
        canvas,
        OVERLAY_FOOTER,
        centered(OVERLAY_FOOTER),
        box_y + box_height - 16,
        GRAY_TEXT,
    );
    OverlayOrigin {
        x: box_x + (box_width - width) / 2,
        y: box_y + 28,
    }
}

/// Width and height of one help column.
fn help_column_layout(sections: &[HelpSection]) -> (i32, i32) {
    let key_width = sections
        .iter()
        .flat_map(|section| section.rows.iter())
        .map(|row| text_width(row.keys))
        .max()
        .unwrap_or(0);
    let width = sections
        .iter()
        .flat_map(|section| {
            let mut widths = vec![text_width(section.title.unwrap_or(""))];
            widths.extend(
                section
                    .rows
                    .iter()
                    .map(|row| key_width + 8 + text_width(row.action)),
            );
            widths
        })
        .max()
        .unwrap_or(0);
    let height: i32 = sections
        .iter()
        .map(|section| {
            (section.rows.len() as i32 + i32::from(section.title.is_some())) * HELP_LINE_HEIGHT
        })
        .sum::<i32>()
        + (sections.len() as i32 - 1).max(0) * HELP_SECTION_GAP;
    (width, height)
}

/// Draws the help overlay: one frame with the sections laid out in columns,
/// green section titles, white key names and gray actions.
pub fn draw_help_overlay(canvas: &mut PixelCanvas, columns: &[Vec<HelpSection>]) {
    let layouts: Vec<(i32, i32)> = columns
        .iter()
        .map(|column| help_column_layout(column))
        .collect();
    let content_width: i32 = layouts.iter().map(|(width, _)| *width).sum::<i32>()
        + (layouts.len() as i32 - 1).max(0) * HELP_COLUMN_GAP;
    let content_height = layouts.iter().map(|(_, height)| *height).max().unwrap_or(0);
    let origin = draw_overlay_frame(canvas, "help", content_width, content_height);

    let mut column_x = origin.x;
    for (column, (width, _)) in columns.iter().zip(&layouts) {
        let key_width = column
            .iter()
            .flat_map(|section| section.rows.iter())
            .map(|row| text_width(row.keys))
            .max()
            .unwrap_or(0);
        let mut y = origin.y;
        for section in column {
            let top = y;
            y += (section.rows.len() as i32 + i32::from(section.title.is_some()))
                * HELP_LINE_HEIGHT
                + HELP_SECTION_GAP;
            if let Some(title) = section.title {
                draw_text(
                    canvas,
                    title,
                    column_x,
                    top,
                    Color::srgb_u8(0x9e, 0xd0, 0x46),
                );
            }
            let rows_y = if section.title.is_some() {
                top + HELP_LINE_HEIGHT
            } else {
                top
            };
            for (index, row) in section.rows.iter().enumerate() {
                let row_y = rows_y + index as i32 * HELP_LINE_HEIGHT;
                draw_text(canvas, row.keys, column_x, row_y, Color::WHITE);
                draw_text(
                    canvas,
                    row.action,
                    column_x + key_width + 8,
                    row_y,
                    GRAY_TEXT,
                );
            }
        }
        column_x += width + HELP_COLUMN_GAP;
    }
}

/// First line of the about dialog.
pub const ABOUT_FIRST: &str = "this remake version is coded";
/// Byline before the repository button.
pub const ABOUT_BYLINE: &str = "by contributors on ";
/// Label of the repository button.
pub const ABOUT_GITHUB: &str = "github.";
/// Welcome line of the about dialog.
pub const ABOUT_WELCOME: &str = "welcome fork and star.";
/// Public repository of this project.
pub const PROJECT_URL: &str = "https://github.com/iceshell21/battle-city";
/// Width of the about content: the first line, 28 characters.
pub const ABOUT_WIDTH: i32 = 28 * 8;
/// Height of the about content.
pub const ABOUT_HEIGHT: i32 = 80;
/// Green of the repository button.
const GITHUB_GREEN: Color = Color::srgb_u8(0x9e, 0xd0, 0x46);

/// Version shown in the about dialog.
pub fn about_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Build timestamp shown in the about dialog.
///
/// The value is injected at build time by `build.rs` as a locale-style local
/// timestamp (`YYYY/M/D HH:MM:SS`), or from an explicit `BC_BUILD_TIME`
/// environment override. Without either it falls back to `unknown`.
pub fn about_build() -> &'static str {
    option_env!("BC_BUILD_TIME").unwrap_or("unknown")
}

/// Top-left corner of the about content area.
pub fn about_origin() -> (i32, i32) {
    let (box_x, box_y, box_width, _) = overlay_box(ABOUT_WIDTH, ABOUT_HEIGHT);
    (box_x + (box_width - ABOUT_WIDTH) / 2, box_y + 28)
}

/// Hit area of the half-scale version label at (8, 232).
pub fn version_label_hit_area() -> (i32, i32, i32, i32) {
    let width = text_width(&format!("v{}", about_version())) / 2;
    (8 - 2, 232 - 1, width + 4, 8 / 2 + 2)
}

/// Whether a point is inside the version label target.
pub fn version_label_contains(x: i32, y: i32) -> bool {
    let (lx, ly, width, height) = version_label_hit_area();
    (lx..lx + width).contains(&x) && (ly..ly + height).contains(&y)
}

/// Hit area of the repository button: the text expanded like a text button.
pub fn github_hit_area() -> (i32, i32, i32, i32) {
    let (origin_x, origin_y) = about_origin();
    let x = origin_x + text_width(ABOUT_BYLINE);
    let y = origin_y + 12;
    (x - 4, y - 2, text_width(ABOUT_GITHUB) + 8, 8 + 4)
}

/// Draws the about dialog: title, neutral credit, welcome line, version and
/// build, with the gray footer from the shared overlay frame.
pub fn draw_about_overlay(canvas: &mut PixelCanvas) {
    let origin = draw_overlay_frame(canvas, "about", ABOUT_WIDTH, ABOUT_HEIGHT);
    draw_text(canvas, ABOUT_FIRST, origin.x, origin.y, Color::WHITE);
    draw_text(canvas, ABOUT_BYLINE, origin.x, origin.y + 12, Color::WHITE);
    draw_text(
        canvas,
        ABOUT_GITHUB,
        origin.x + text_width(ABOUT_BYLINE),
        origin.y + 12,
        GITHUB_GREEN,
    );
    draw_text(canvas, ABOUT_WELCOME, origin.x, origin.y + 36, Color::WHITE);
    draw_text(
        canvas,
        &format!("version {}", about_version()),
        origin.x,
        origin.y + 60,
        GRAY_TEXT,
    );
    draw_text(
        canvas,
        &format!("build {}", about_build()),
        origin.x,
        origin.y + 72,
        GRAY_TEXT,
    );
    bevy::log::debug!("about overlay drawn");
}

/// Opening state of the about dialog.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AboutState {
    open: bool,
}

/// Outcome of a click on the about dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AboutClick {
    /// The click only closed the dialog.
    Close,
    /// The click hit the repository button: open the link and close.
    OpenGithub,
}

impl AboutState {
    /// Whether the dialog is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the dialog; returns false when it was already open.
    pub fn open(&mut self) -> bool {
        if self.open {
            return false;
        }
        self.open = true;
        bevy::log::debug!("about overlay opened");
        true
    }

    /// Closes the dialog; returns false when it was already closed.
    pub fn close(&mut self) -> bool {
        if !self.open {
            return false;
        }
        self.open = false;
        bevy::log::debug!("about overlay closed");
        true
    }

    /// Handles a key while the dialog is open.
    ///
    /// Every key is consumed while open, so nothing behind the dialog sees
    /// it. `?`, Escape, Enter or a player's fire key closes the dialog, and
    /// that same key is consumed, so it cannot reopen it in the same press.
    pub fn handle_key(&mut self, key: PhysicalKey, controls: &[PlayerControls]) -> bool {
        if !self.open {
            return false;
        }
        if overlay_closes_key(key, controls) {
            self.close();
        }
        true
    }

    /// Handles a click; `None` when the dialog is closed.
    ///
    /// Any click closes the dialog; a click on the repository button also
    /// reports the link to open.
    pub fn handle_click(&mut self, x: i32, y: i32) -> Option<AboutClick> {
        if !self.open {
            return None;
        }
        self.close();
        let (gx, gy, width, height) = github_hit_area();
        if (gx..gx + width).contains(&x) && (gy..gy + height).contains(&y) {
            Some(AboutClick::OpenGithub)
        } else {
            Some(AboutClick::Close)
        }
    }
}

/// Whether a key closes an overlay: `?`, Escape, Enter or a player's fire key.
pub fn overlay_closes_key(key: PhysicalKey, controls: &[PlayerControls]) -> bool {
    if matches!(
        key,
        PhysicalKey::Slash | PhysicalKey::Escape | PhysicalKey::Enter
    ) {
        return true;
    }
    controls
        .iter()
        .any(|control| crate::input::physical_key(control.fire) == Some(key))
}

/// Platform command that opens a URL, if this platform has one.
fn browser_command() -> Option<std::process::Command> {
    #[cfg(target_os = "windows")]
    {
        let mut command = std::process::Command::new("cmd");
        command.args(["/C", "start", ""]);
        Some(command)
    }
    #[cfg(target_os = "macos")]
    {
        Some(std::process::Command::new("open"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Some(std::process::Command::new("xdg-open"))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
    {
        None
    }
}

/// Opens a URL in the system browser.
pub fn open_url(url: &str) -> std::io::Result<()> {
    let Some(mut command) = browser_command() else {
        return Err(std::io::Error::other(
            "no browser launcher on this platform",
        ));
    };
    let status = command.arg(url).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "browser launcher exited with {status}"
        )))
    }
}

/// Applies a click outcome: opens the project page when the button was hit.
pub fn apply_about_click(click: AboutClick) {
    if click != AboutClick::OpenGithub {
        return;
    }
    match open_url(PROJECT_URL) {
        Ok(()) => bevy::log::info!(url = PROJECT_URL, "opened project page"),
        Err(error) => bevy::log::warn!(%error, "failed to open the project page"),
    }
}

/// Opening state of the help overlay.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HelpState {
    open: bool,
}

impl HelpState {
    /// Whether the help overlay is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the overlay; false when it was already open.
    pub fn show(&mut self) -> bool {
        if self.open {
            return false;
        }
        self.open = true;
        bevy::log::debug!("help overlay opened");
        true
    }

    /// Closes the overlay; false when it was already closed.
    pub fn close(&mut self) -> bool {
        if !self.open {
            return false;
        }
        self.open = false;
        bevy::log::debug!("help overlay closed");
        true
    }

    /// Global `?` handler: opens the help when it is closed, enabled, not
    /// already consumed by another overlay, and the key is `?`.
    ///
    /// Returns whether the key was consumed.
    pub fn handle_open_key(&mut self, key: PhysicalKey, enabled: bool, consumed: bool) -> bool {
        if self.open || !enabled || consumed || key != PhysicalKey::Slash {
            return false;
        }
        self.show();
        true
    }

    /// Keys while open: every key is consumed, and `?`, Escape, Enter or a
    /// fire key closes the overlay.
    pub fn handle_key(&mut self, key: PhysicalKey, controls: &[PlayerControls]) -> bool {
        if !self.open {
            return false;
        }
        if overlay_closes_key(key, controls) {
            self.close();
        }
        true
    }

    /// Click on the overlay: closes it and consumes the click.
    pub fn handle_click(&mut self) -> bool {
        self.close()
    }
}

/// Hit area of the `?` help button at (240, 228), expanded by 0.8 rounded to
/// one pixel like the other text buttons.
pub fn help_button_hit_area() -> (i32, i32, i32, i32) {
    let spread = 0.8_f64.round() as i32;
    (240 - spread, 228 - spread, 8 + 2 * spread, 8 + 2 * spread)
}

/// Whether a point is inside the `?` help button.
pub fn help_button_contains(x: i32, y: i32) -> bool {
    let (bx, by, width, height) = help_button_hit_area();
    (bx..bx + width).contains(&x) && (by..by + height).contains(&y)
}

/// Click target of the options gear: the 8x8 icon expanded by 0.05 blocks,
/// rounded to whole pixels.
pub fn gear_hit_area() -> (i32, i32, i32, i32) {
    let spread = (0.05 * BLOCK_SIZE).round() as i32;
    let x = 14 * BLOCK_SIZE as i32 - spread;
    let y = (14.25 * BLOCK_SIZE).round() as i32 - spread;
    (x, y, 8 + 2 * spread, 8 + 2 * spread)
}

/// Whether a point is inside the options gear target.
pub fn gear_contains(x: i32, y: i32) -> bool {
    let (gx, gy, width, height) = gear_hit_area();
    (gx..gx + width).contains(&x) && (gy..gy + height).contains(&y)
}

/// Help columns of the title screen.
pub fn title_help_columns() -> Vec<Vec<HelpSection>> {
    vec![vec![HelpSection {
        title: None,
        rows: vec![
            HelpRow {
                keys: "up/down",
                action: "select",
            },
            HelpRow {
                keys: "fire",
                action: "confirm",
            },
            HelpRow {
                keys: "o",
                action: "options",
            },
        ],
    }]]
}

/// Maps one key to a title menu key: arrows, Enter and both players' bindings.
pub fn title_menu_key(key: PhysicalKey, controls: &[PlayerControls]) -> Option<MenuKey> {
    match key {
        PhysicalKey::ArrowUp => return Some(MenuKey::Up),
        PhysicalKey::ArrowDown => return Some(MenuKey::Down),
        PhysicalKey::Enter => return Some(MenuKey::Confirm),
        _ => {}
    }
    for control in controls {
        for (code, menu) in [
            (control.fire, MenuKey::Confirm),
            (control.up, MenuKey::Up),
            (control.down, MenuKey::Down),
        ] {
            if physical_key(code) == Some(key) {
                return Some(menu);
            }
        }
    }
    None
}

/// State of the title screen: menu view and open overlays.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
pub struct TitleScreen {
    /// Menu and LAN entry state.
    pub view: TitleView,
    /// About dialog state.
    pub about: AboutState,
    /// Help overlay state.
    pub help: HelpState,
}

impl TitleScreen {
    /// Creates the screen with the LAN entry enabled when available.
    pub fn new(lan: bool) -> Self {
        Self {
            view: TitleView::new(lan),
            about: AboutState::default(),
            help: HelpState::default(),
        }
    }

    /// Returns to the initial selection and closed overlays, keeping the LAN
    /// entry availability already probed.
    fn reset(&mut self) {
        let lan = self.view.lan;
        self.view = TitleView::new(lan);
        self.about = AboutState::default();
        self.help = HelpState::default();
        bevy::log::debug!(lan, "title screen state reset");
    }
}

/// State of the one-shot LAN relay probe.
#[derive(Debug)]
struct LanProbeState {
    receiver: Option<Receiver<bool>>,
    resolved: Option<bool>,
}

/// One-shot background probe of whether a LAN relay is reachable.
#[derive(Resource, Debug)]
pub struct LanProbe {
    state: Mutex<LanProbeState>,
}

impl Default for LanProbe {
    fn default() -> Self {
        Self {
            state: Mutex::new(LanProbeState {
                receiver: None,
                resolved: None,
            }),
        }
    }
}

impl LanProbe {
    /// Creates a probe already resolved to the given availability.
    pub fn resolved(available: bool) -> Self {
        Self {
            state: Mutex::new(LanProbeState {
                receiver: None,
                resolved: Some(available),
            }),
        }
    }

    /// Starts the background probe unless one is already running or resolved.
    fn start(&self) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if state.resolved.is_some() || state.receiver.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        state.receiver = Some(receiver);
        std::thread::spawn(move || {
            let available = relay_reachable();
            let _ = sender.send(available);
        });
    }

    /// Polls the background probe and returns the resolved availability.
    fn poll(&self) -> Option<bool> {
        let Ok(mut state) = self.state.lock() else {
            return None;
        };
        if let Some(receiver) = state.receiver.as_ref() {
            match receiver.try_recv() {
                Ok(available) => {
                    state.receiver = None;
                    state.resolved = Some(available);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    state.receiver = None;
                    state.resolved = Some(false);
                }
            }
        }
        state.resolved
    }
}

/// Snapshot of the state that affects the baked title canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TitleRenderKey {
    view: TitleView,
    about: bool,
    help: bool,
    score: String,
}

/// Baked state of the title layer.
#[derive(Resource, Default)]
pub struct TitleRender {
    last: Option<TitleRenderKey>,
    image: Option<Handle<Image>>,
    pending_removal: Option<Handle<Image>>,
    visible: bool,
}

/// Resets the title state when the route enters the title screen.
fn title_lifecycle(
    history: Res<RouteHistory>,
    mut screen: ResMut<TitleScreen>,
    mut was_on_title: Local<bool>,
) {
    let on_title = matches!(history.current(), Some(Route::Title));
    if on_title && !*was_on_title {
        screen.reset();
    }
    *was_on_title = on_title;
}

/// Starts and polls the LAN relay probe, enabling the menu entry when reachable.
fn probe_lan(
    probe: Res<LanProbe>,
    mut screen: ResMut<TitleScreen>,
    mut logged_unavailable: Local<bool>,
) {
    probe.start();
    let Some(available) = probe.poll() else {
        return;
    };
    if available {
        if !screen.view.lan {
            screen.view.menu.enable_lan();
            screen.view.lan = true;
            bevy::log::info!("LAN relay reachable, enabling the title LAN entry");
        }
    } else if !*logged_unavailable {
        *logged_unavailable = true;
        bevy::log::debug!("LAN relay not reachable, title LAN entry stays hidden");
    }
}

/// Whether a point is inside a menu row's text button.
fn title_choice_at(view: &TitleView, x: i32, y: i32) -> Option<Choice> {
    let row = view.menu.row_height();
    let point = (x, y);
    view.menu
        .choices()
        .iter()
        .enumerate()
        .find_map(|(index, choice)| {
            let row_y = 8 * BLOCK_SIZE as i32 + (index as f64 * row).round() as i32;
            let button = TextButton::new(choice.label(), 5 * BLOCK_SIZE as i32 + 8, row_y);
            button.hit_rect().contains(point).then_some(*choice)
        })
}

/// Applies one key press to the title screen; returns whether it was consumed.
fn handle_title_key(
    screen: &mut TitleScreen,
    history: &mut RouteHistory,
    bindings: &Bindings,
    key: PhysicalKey,
    repeat: bool,
) -> bool {
    let controls = bindings.players;
    if screen.about.is_open() {
        if repeat {
            return true;
        }
        return screen.about.handle_key(key, &controls);
    }
    if screen.help.is_open() {
        if repeat {
            return true;
        }
        return screen.help.handle_key(key, &controls);
    }
    if !repeat && screen.help.handle_open_key(key, true, false) {
        return true;
    }
    if key == PhysicalKey::KeyO
        && !repeat
        && options_shortcut_allowed(bindings, OPTIONS_SHORTCUT_KEY)
    {
        bevy::log::debug!("title options shortcut pressed");
        history.push(Route::Options);
        return true;
    }
    let Some(menu_key) = title_menu_key(key, &controls) else {
        return false;
    };
    match menu_key {
        MenuKey::Up | MenuKey::Down => {
            let before = screen.view.menu.selected();
            screen.view.menu.handle(menu_key);
            let after = screen.view.menu.selected();
            if before != after {
                bevy::log::debug!(?after, "title menu selection changed");
            }
            true
        }
        MenuKey::Confirm => {
            if let Some(route) = screen.view.menu.handle(MenuKey::Confirm) {
                bevy::log::debug!(?route, "title menu route activated");
                history.push(route);
            }
            true
        }
    }
}

/// Applies one pointer click release on the title screen.
fn handle_title_click(screen: &mut TitleScreen, history: &mut RouteHistory, x: i32, y: i32) {
    if screen.about.is_open() {
        if let Some(click) = screen.about.handle_click(x, y) {
            apply_about_click(click);
        }
        return;
    }
    if screen.help.is_open() {
        screen.help.handle_click();
        return;
    }
    if help_button_contains(x, y) {
        screen.help.show();
        return;
    }
    if gear_contains(x, y) {
        bevy::log::debug!("title options gear clicked");
        history.push(Route::Options);
        return;
    }
    if version_label_contains(x, y) {
        screen.about.open();
        return;
    }
    if let Some(choice) = title_choice_at(&screen.view, x, y) {
        bevy::log::debug!(?choice, "title menu row clicked");
        history.push(choice.route());
    }
}

/// Keyboard input of the title screen.
fn title_keyboard(
    mut keys: MessageReader<KeyboardInput>,
    mut screen: ResMut<TitleScreen>,
    mut history: ResMut<RouteHistory>,
    store: Res<UiStore>,
) {
    let events: Vec<_> = keys.read().collect();
    if !matches!(history.current(), Some(Route::Title)) {
        return;
    }
    for event in events {
        if event.state != ButtonState::Pressed {
            continue;
        }
        if !matches!(history.current(), Some(Route::Title)) {
            break;
        }
        handle_title_key(
            &mut screen,
            &mut history,
            &store.bindings,
            event.key_code,
            event.repeat,
        );
    }
}

/// Pointer hover and click input of the title screen.
fn title_pointer(
    pointer: Res<ScreenPointer>,
    mut screen: ResMut<TitleScreen>,
    mut history: ResMut<RouteHistory>,
    mut hovered: Local<Option<Choice>>,
) {
    if !matches!(history.current(), Some(Route::Title)) {
        *hovered = None;
        return;
    }
    let (x, y) = pointer.pointer.position();
    let menu_open = !screen.about.is_open() && !screen.help.is_open();
    if pointer.pointer.is_inside() && menu_open {
        match title_choice_at(&screen.view, x, y) {
            Some(choice) => {
                if *hovered != Some(choice) {
                    screen.view.menu.select(choice);
                    *hovered = Some(choice);
                    bevy::log::debug!(?choice, "title menu hovered");
                }
            }
            None => *hovered = None,
        }
    } else {
        *hovered = None;
    }
    if pointer.pointer.just_released() {
        handle_title_click(&mut screen, &mut history, x, y);
    }
}

/// Render resources shared by the title layer bake.
#[derive(SystemParam)]
struct TitleBake<'w> {
    store: Res<'w, UiStore>,
    atlas: Option<Res<'w, SharedAtlas>>,
    images: ResMut<'w, Assets<Image>>,
    render: ResMut<'w, TitleRender>,
}

/// Bakes the title layer while the title route is shown and hides it otherwise.
fn sync_title_overlay(
    mut commands: Commands,
    history: Res<RouteHistory>,
    screen: Res<TitleScreen>,
    mut bake: TitleBake,
    layer: Query<Entity, With<TitleLayer>>,
) {
    let Ok(entity) = layer.single() else {
        return;
    };
    if let Some(old) = bake.render.pending_removal.take() {
        bake.images.remove(&old);
    }
    if !matches!(history.current(), Some(Route::Title)) {
        if bake.render.visible {
            if let Some(old) = bake.render.image.take() {
                bake.render.pending_removal = Some(old);
            }
            bake.render.last = None;
            bake.render.visible = false;
            commands.entity(entity).insert(Visibility::Hidden);
            bevy::log::debug!("title screen hidden");
        }
        return;
    }
    let Some(atlas) = bake.atlas.as_ref() else {
        return;
    };
    let key = TitleRenderKey {
        view: screen.view.clone(),
        about: screen.about.is_open(),
        help: screen.help.is_open(),
        score: score_line(&bake.store),
    };
    if bake.render.visible && bake.render.last.as_ref() == Some(&key) {
        return;
    }
    let mut canvas = match render_title(&screen.view, &bake.store, &atlas.0) {
        Ok(canvas) => canvas,
        Err(error) => {
            bevy::log::error!(%error, "title screen failed to render");
            return;
        }
    };
    if screen.help.is_open() {
        draw_help_overlay(&mut canvas, &title_help_columns());
    }
    if screen.about.is_open() {
        draw_about_overlay(&mut canvas);
    }
    let handle = bake.images.add(image_from_canvas(&canvas));
    bake.render.pending_removal = bake.render.image.replace(handle.clone());
    bake.render.last = Some(key);
    bake.render.visible = true;
    commands
        .entity(entity)
        .insert((Sprite::from_image(handle), Visibility::Visible));
    bevy::log::debug!(
        lan = screen.view.lan,
        about = screen.about.is_open(),
        help = screen.help.is_open(),
        "title screen baked"
    );
}

/// Title screen plugin: bakes the title layer and drives its menu and overlays.
#[derive(Debug, Clone, Copy, Default)]
pub struct TitlePlugin;

impl Plugin for TitlePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LanProbe>()
            .init_resource::<TitleScreen>()
            .init_resource::<TitleRender>()
            .init_resource::<crate::render::ui::ScreenPointer>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<KeyboardInput>()
            .add_systems(
                Update,
                (title_lifecycle, probe_lan, title_keyboard, title_pointer)
                    .chain()
                    .in_set(BattleSet::Feed),
            )
            .add_systems(
                Update,
                sync_title_overlay
                    .after(BattleSet::Bake)
                    .before(RenderSet::Mount),
            );
    }
}

#[cfg(test)]
#[path = "../../tests/unit/title.rs"]
mod tests;
