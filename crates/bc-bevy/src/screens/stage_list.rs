//! Stage list screen model and rendering: tabs, card grid, pager, card
//! actions, import/export and help.
//!
//! The model is pure: key handling returns [`StageListAction`] values that the
//! caller turns into route changes, store writes or file dialogs. Blocking
//! messages go through the shared popup state.

use bc_core::types::RawStageConfig;
use bevy::prelude::*;

use crate::render::atlas::{MissingTexture, SpriteAtlas};
use crate::render::draw::PixelCanvas;
use crate::render::preview::render_stage_preview;
use crate::render::text::{draw_text, draw_text_half, text_width};
use crate::render::ui::{
    draw_editor_grid, draw_focus_frame, HitArea, PopupResult, PopupState, TextButton, GRAY_TEXT,
    HOVER_PINK,
};
use crate::screens::editor::MAX_BOT_GROUPS;
use crate::screens::pause::MenuKey;
use crate::screens::route::StageListTab;

/// Message shown when a stage has too many bot groups.
pub const TOO_MANY_GROUPS: &str = "At most 4 bot groups are supported.";
/// Cards per page.
pub const PER_PAGE: usize = 6;
/// Cards per row.
pub const COLUMNS: usize = 3;
/// Left gap of the card grid.
pub const GAP: i32 = 25;
/// Side of one card preview.
pub const CARD_SIZE: i32 = 52;
/// Horizontal card pitch.
pub const CARD_PITCH: i32 = 77;
/// Vertical card pitch.
pub const CARD_ROW_PITCH: i32 = 70;
/// Y of the card grid.
pub const CARDS_Y: i32 = 40;
/// Y of the pager row.
pub const PAGER_Y: i32 = 192;
/// X origin of the pager.
pub const PAGER_X: i32 = 104;
/// Y of the bottom menu.
pub const MENU_Y: i32 = 216;
/// X origin of the bottom menu.
pub const MENU_X: i32 = 88;

/// Keyboard focus of the stage list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// The default/custom tabs.
    Tabs,
    /// One card, optionally inside its action row.
    Cards {
        /// Card index on the page.
        index: usize,
        /// Focused action, if the action row is active.
        action: Option<usize>,
    },
    /// The bottom menu.
    Menu {
        /// Menu index.
        index: usize,
    },
}

impl Default for Focus {
    fn default() -> Self {
        Self::Cards {
            index: 0,
            action: None,
        }
    }
}

/// One action of a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    /// Play in single-player.
    PlaySingle,
    /// Play in two-player.
    PlayMulti,
    /// Edit the stage.
    Edit,
    /// Delete the stage (custom only).
    Delete,
    /// Export the stage.
    Download,
}

impl CardAction {
    /// Label shown in the action row.
    pub fn label(self) -> &'static str {
        match self {
            Self::PlaySingle => "Ⅰ",
            Self::PlayMulti => "Ⅱ",
            Self::Edit => "edit",
            Self::Delete => "x",
            Self::Download => "↓",
        }
    }

    /// X in the half-scale action row.
    pub fn x(self) -> i32 {
        match self {
            Self::PlaySingle => 0,
            Self::PlayMulti => 16,
            Self::Edit => 32,
            Self::Delete => 80,
            Self::Download => 96,
        }
    }
}

/// What a key or action asks the caller to do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum StageListAction {
    /// Nothing to do.
    #[default]
    None,
    /// Switch the tab and show its first page.
    SwitchTab(StageListTab),
    /// Show another page of the current tab.
    Page(u32),
    /// Start a battle for the stage.
    Play {
        /// Stage name.
        stage_name: String,
        /// Two-player mode.
        multi: bool,
    },
    /// Open the editor with this stage.
    Edit(RawStageConfig),
    /// Open the empty editor.
    OpenEditor,
    /// Delete the custom stage with this name.
    Delete(String),
    /// Export the stage.
    Download(RawStageConfig),
    /// Open the import dialog.
    Upload,
    /// Leave the screen.
    Back,
    /// A popup alert was opened with this message.
    Alert(String),
}

/// Stage list state of one visit.
#[derive(Debug, Default)]
pub struct StageList {
    /// Current tab.
    pub tab: StageListTab,
    /// Current 1-based page.
    pub page: u32,
    /// Keyboard focus.
    pub focus: Focus,
    /// Open popup.
    pub popup: PopupState,
    /// Stage waiting for a delete confirmation.
    pending_delete: Option<String>,
}

impl StageList {
    /// Creates the screen on a tab and page.
    pub fn new(tab: StageListTab, page: u32) -> Self {
        Self {
            tab,
            page: page.max(1),
            focus: Focus::default(),
            popup: PopupState::default(),
            pending_delete: None,
        }
    }

    /// Maximum page of a list length.
    pub fn max_page(count: usize) -> u32 {
        count.div_ceil(PER_PAGE).max(1) as u32
    }

    /// Stages of one page.
    pub fn page_stages<'a>(&self, stages: &'a [RawStageConfig]) -> &'a [RawStageConfig] {
        let start = (self.page.saturating_sub(1) as usize) * PER_PAGE;
        let end = (start + PER_PAGE).min(stages.len());
        stages.get(start..end).unwrap_or(&[])
    }

    /// Focus reconciled with the current page.
    pub fn current(&self, count: usize) -> Focus {
        match self.focus {
            Focus::Cards { .. } if count == 0 => Focus::Menu { index: 0 },
            Focus::Cards { index, .. } if index >= count => Focus::Cards {
                index: count - 1,
                action: None,
            },
            other => other,
        }
    }

    /// Stage under the focus, when a card is focused.
    pub fn focused_stage<'a>(&self, stages: &'a [RawStageConfig]) -> Option<&'a RawStageConfig> {
        let page = self.page_stages(stages);
        match self.current(page.len()) {
            Focus::Cards { index, .. } => page.get(index),
            _ => None,
        }
    }

    /// Actions available on a card.
    pub fn card_actions(&self) -> Vec<CardAction> {
        let mut actions = vec![
            CardAction::PlaySingle,
            CardAction::PlayMulti,
            CardAction::Edit,
        ];
        if self.tab == StageListTab::Custom {
            actions.push(CardAction::Delete);
        }
        actions.push(CardAction::Download);
        actions
    }

    /// Switches tab and resets the page.
    pub fn switch_tab(&mut self, tab: StageListTab) -> StageListAction {
        if self.tab == tab {
            return StageListAction::None;
        }
        self.tab = tab;
        self.page = 1;
        bevy::log::debug!(?tab, "stage list tab switched");
        StageListAction::SwitchTab(tab)
    }

    /// Sets the page, clamped to the list.
    pub fn set_page(&mut self, page: u32, count: usize) -> StageListAction {
        let page = page.clamp(1, Self::max_page(count));
        if self.page == page {
            return StageListAction::None;
        }
        self.page = page;
        StageListAction::Page(page)
    }

    /// Handles one menu key.
    pub fn handle_key(&mut self, key: MenuKey, stages: &[RawStageConfig]) -> StageListAction {
        if self.popup.is_open() {
            return self.handle_popup_key(key);
        }
        let count = self.page_stages(stages).len();
        match self.current(count) {
            Focus::Tabs => self.on_tabs_key(key, count),
            Focus::Cards { index, action } => match action {
                None => self.on_cards_key(key, index, stages),
                Some(action) => self.on_action_key(key, index, action, stages),
            },
            Focus::Menu { index } => self.on_menu_key(key, index, count),
        }
    }

    /// Feeds a key to the open popup and applies its answer.
    fn handle_popup_key(&mut self, key: MenuKey) -> StageListAction {
        let result = self
            .popup
            .handle_key(crate::screens::editor::popup_key(key));
        match result {
            Some(PopupResult::Yes) => match self.pending_delete.take() {
                Some(name) => StageListAction::Delete(name),
                None => StageListAction::None,
            },
            Some(_) => {
                self.pending_delete = None;
                StageListAction::None
            }
            None => StageListAction::None,
        }
    }

    /// Keys of the tabs.
    fn on_tabs_key(&mut self, key: MenuKey, count: usize) -> StageListAction {
        match key {
            MenuKey::Left | MenuKey::Right => {
                let next = if self.tab == StageListTab::Default {
                    StageListTab::Custom
                } else {
                    StageListTab::Default
                };
                self.switch_tab(next)
            }
            MenuKey::Down | MenuKey::Confirm => {
                self.focus = if count > 0 {
                    Focus::Cards {
                        index: 0,
                        action: None,
                    }
                } else {
                    Focus::Menu { index: 0 }
                };
                StageListAction::None
            }
            MenuKey::Back => StageListAction::Back,
            _ => StageListAction::None,
        }
    }

    /// Keys of the card grid.
    fn on_cards_key(
        &mut self,
        key: MenuKey,
        index: usize,
        stages: &[RawStageConfig],
    ) -> StageListAction {
        let count = self.page_stages(stages).len();
        let col = index % COLUMNS;
        match key {
            MenuKey::Left if col > 0 => {
                self.focus = Focus::Cards {
                    index: index - 1,
                    action: None,
                };
                StageListAction::None
            }
            MenuKey::Left if self.page > 1 => {
                let action = self.set_page(self.page - 1, stages.len());
                self.focus = Focus::Cards {
                    index: index + COLUMNS - 1,
                    action: None,
                };
                action
            }
            MenuKey::Right if col + 1 < COLUMNS && index + 1 < count => {
                self.focus = Focus::Cards {
                    index: index + 1,
                    action: None,
                };
                StageListAction::None
            }
            MenuKey::Right if self.page < Self::max_page(stages.len()) => {
                let action = self.set_page(self.page + 1, stages.len());
                self.focus = Focus::Cards {
                    index: index - col,
                    action: None,
                };
                action
            }
            MenuKey::Up => {
                self.focus = if index >= COLUMNS {
                    Focus::Cards {
                        index: index - COLUMNS,
                        action: None,
                    }
                } else {
                    Focus::Tabs
                };
                StageListAction::None
            }
            MenuKey::Down => {
                self.focus = if index + COLUMNS < count {
                    Focus::Cards {
                        index: index + COLUMNS,
                        action: None,
                    }
                } else {
                    Focus::Menu { index: 0 }
                };
                StageListAction::None
            }
            MenuKey::Confirm => {
                self.focus = Focus::Cards {
                    index,
                    action: Some(0),
                };
                StageListAction::None
            }
            MenuKey::Back => StageListAction::Back,
            _ => StageListAction::None,
        }
    }

    /// Keys of a card's action row.
    fn on_action_key(
        &mut self,
        key: MenuKey,
        index: usize,
        action: usize,
        stages: &[RawStageConfig],
    ) -> StageListAction {
        let Some(stage) = self.page_stages(stages).get(index).cloned() else {
            return StageListAction::None;
        };
        let actions = self.card_actions();
        match key {
            MenuKey::Left | MenuKey::Right => {
                let delta = if key == MenuKey::Left { -1 } else { 1 };
                let next = (action as i32 + delta).rem_euclid(actions.len() as i32) as usize;
                self.focus = Focus::Cards {
                    index,
                    action: Some(next),
                };
                StageListAction::None
            }
            MenuKey::Confirm => match actions.get(action) {
                Some(CardAction::PlaySingle) => StageListAction::Play {
                    stage_name: stage.name.clone(),
                    multi: false,
                },
                Some(CardAction::PlayMulti) => StageListAction::Play {
                    stage_name: stage.name.clone(),
                    multi: true,
                },
                Some(CardAction::Edit) => {
                    if stage.bots.len() > MAX_BOT_GROUPS {
                        self.popup.alert(TOO_MANY_GROUPS);
                        return StageListAction::Alert(String::from(TOO_MANY_GROUPS));
                    }
                    StageListAction::Edit(stage)
                }
                Some(CardAction::Delete) => {
                    let message = format!("Delete stage {}?", stage.name);
                    self.pending_delete = Some(stage.name.clone());
                    self.popup.confirm(&message);
                    StageListAction::None
                }
                Some(CardAction::Download) => StageListAction::Download(stage),
                None => StageListAction::None,
            },
            _ => {
                self.focus = Focus::Cards {
                    index,
                    action: None,
                };
                StageListAction::None
            }
        }
    }

    /// Keys of the bottom menu.
    fn on_menu_key(&mut self, key: MenuKey, index: usize, count: usize) -> StageListAction {
        match key {
            MenuKey::Left => {
                self.focus = Focus::Menu {
                    index: index.saturating_sub(1),
                };
                StageListAction::None
            }
            MenuKey::Right => {
                self.focus = Focus::Menu {
                    index: (index + 1).min(2),
                };
                StageListAction::None
            }
            MenuKey::Up => {
                self.focus = if count > COLUMNS {
                    Focus::Cards {
                        index: COLUMNS,
                        action: None,
                    }
                } else if count > 0 {
                    Focus::Cards {
                        index: 0,
                        action: None,
                    }
                } else {
                    Focus::Tabs
                };
                StageListAction::None
            }
            MenuKey::Confirm => match index {
                0 => StageListAction::OpenEditor,
                1 => StageListAction::Upload,
                _ => StageListAction::Back,
            },
            MenuKey::Back => StageListAction::Back,
            _ => StageListAction::None,
        }
    }
}

/// Outcome of importing a stage file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadOutcome {
    /// The text is not a valid stage.
    Invalid,
    /// Too many bot groups to display.
    TooManyGroups,
    /// The name collides with a built-in stage.
    BuiltinName(String),
    /// The name collides with a custom stage; ask before replacing.
    ConfirmOverride(RawStageConfig),
    /// The stage is ready to be added.
    Save(RawStageConfig),
}

/// Parses and validates an imported stage file (RON, the project format).
pub fn upload_stage(
    text: &str,
    builtin: &[RawStageConfig],
    custom: &[RawStageConfig],
) -> UploadOutcome {
    let Ok(mut stage) = ron::from_str::<RawStageConfig>(text) else {
        return UploadOutcome::Invalid;
    };
    if bc_core::map::parse_stage(&stage).is_err() {
        return UploadOutcome::Invalid;
    }
    stage.custom = true;
    if stage.bots.len() > MAX_BOT_GROUPS {
        return UploadOutcome::TooManyGroups;
    }
    if builtin.iter().any(|candidate| candidate.name == stage.name) {
        return UploadOutcome::BuiltinName(stage.name);
    }
    if custom.iter().any(|candidate| candidate.name == stage.name) {
        return UploadOutcome::ConfirmOverride(stage);
    }
    UploadOutcome::Save(stage)
}

/// Serialized export of a stage without the custom flag.
pub fn download_payload(stage: &RawStageConfig) -> Result<String, ron::Error> {
    let mut stage = stage.clone();
    stage.custom = false;
    ron::ser::to_string_pretty(&stage, ron::ser::PrettyConfig::default())
}

/// File name of an exported stage.
pub fn download_name(stage: &RawStageConfig) -> String {
    format!("stage-{}.ron", stage.name)
}

/// Renders the whole stage list screen.
pub fn render_stage_list(
    screen: &StageList,
    stages: &[RawStageConfig],
    atlas: &SpriteAtlas,
) -> Result<PixelCanvas, MissingTexture> {
    let mut canvas = PixelCanvas::new(256, 240);
    canvas.rect(0, 0, 256, 240, Color::srgb_u8(0x33, 0x33, 0x33));
    draw_editor_grid(&mut canvas, None);

    draw_text(&mut canvas, "stages", 8, 8, Color::WHITE);
    for (tab, label, x) in [
        (StageListTab::Default, "default", 72),
        (StageListTab::Custom, "custom", 136),
    ] {
        let mut button = TextButton::new(label, x, 8);
        button.selected = screen.tab == tab;
        button.draw(&mut canvas);
    }
    if let Focus::Tabs = screen.current(screen.page_stages(stages).len()) {
        draw_focus_frame(&mut canvas, HitArea::new(66, 4, 124, 16));
    }

    let page = screen.page_stages(stages);
    if page.is_empty() {
        draw_text(
            &mut canvas,
            "No custom stage.",
            8,
            48,
            Color::srgb_u8(0x66, 0x66, 0x66),
        );
    }
    let current = screen.current(page.len());
    for (index, stage) in page.iter().enumerate() {
        let x = GAP + (index % COLUMNS) as i32 * CARD_PITCH;
        let y = CARDS_Y + (index / COLUMNS) as i32 * CARD_ROW_PITCH;
        let preview = bc_core::map::parse_stage_map(&stage.map)
            .ok()
            .and_then(|terrain| render_stage_preview(&terrain, atlas).ok());
        match &preview {
            Some(preview) => canvas.blit_resampled(preview, x, y, 0.25),
            None => {
                canvas.rect(x, y, CARD_SIZE as u32, CARD_SIZE as u32, Color::BLACK);
            }
        }
        draw_text_half(
            &mut canvas,
            &stage.name,
            x,
            y,
            Color::srgb_u8(0xdd, 0x26, 0x64),
        );
        if matches!(current, Focus::Cards { index: focus, .. } if focus == index) {
            draw_focus_frame(
                &mut canvas,
                HitArea::new(x - 2, y - 2, CARD_SIZE + 4, CARD_SIZE + 4),
            );
        }
        let focused_action = match current {
            Focus::Cards {
                index: focus,
                action,
            } if focus == index => action,
            _ => None,
        };
        for (action_index, action) in screen.card_actions().iter().enumerate() {
            let focused = focused_action == Some(action_index);
            draw_half_button(
                &mut canvas,
                action.label(),
                x + action.x() / 2,
                y + CARD_SIZE + 4,
                focused,
            );
        }
    }

    let page_count = StageList::max_page(stages.len());
    draw_pager_button(&mut canvas, "←", PAGER_X, PAGER_Y, screen.page == 1);
    draw_text(
        &mut canvas,
        &screen.page.to_string(),
        PAGER_X + 20,
        PAGER_Y,
        Color::WHITE,
    );
    draw_pager_button(
        &mut canvas,
        "→",
        PAGER_X + 40,
        PAGER_Y,
        screen.page >= page_count,
    );

    for (index, label) in ["editor", "upload", "back"].iter().enumerate() {
        let mut button = TextButton::new(label, MENU_X + 56 * index as i32, MENU_Y);
        button.focused = matches!(current, Focus::Menu { index: focus } if focus == index);
        button.draw(&mut canvas);
    }

    draw_text(&mut canvas, "?", 240, 228, Color::WHITE);
    screen.popup.draw(&mut canvas);
    if screen.popup.is_open() {
        return Ok(canvas);
    }
    bevy::log::debug!(?screen.tab, page = screen.page, "stage list rendered");
    Ok(canvas)
}

/// Draws a half-scale text button surface and label.
fn draw_half_button(canvas: &mut PixelCanvas, label: &str, x: i32, y: i32, focused: bool) {
    if focused {
        let width = text_width(label) / 2 + 4;
        canvas.rect(x - 2, y - 1, width as u32, 6, HOVER_PINK);
    }
    draw_text_half(
        canvas,
        label,
        x,
        y,
        if focused { Color::BLACK } else { GRAY_TEXT },
    );
}

/// Draws a page arrow as a disabled-aware text button.
fn draw_pager_button(canvas: &mut PixelCanvas, label: &str, x: i32, y: i32, disabled: bool) {
    let color = if disabled {
        Color::srgb_u8(0x77, 0x77, 0x77)
    } else {
        Color::WHITE
    };
    draw_text(canvas, label, x, y, color);
}

#[cfg(test)]
#[path = "../../tests/unit/stage_list.rs"]
mod tests;
