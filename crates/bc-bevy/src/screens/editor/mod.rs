//! Editor screen model: stage editing, focus, painting and save checks.
//!
//! The editor has two views (config and map) sharing one focus state. Focus is
//! normalized before every use, so switching views with the mouse never leaves
//! the keyboard in a region the view does not show. The model is pure: it
//! returns [`EditorAction`] values and the caller performs route changes,
//! storage writes and popup interaction.

pub mod render;
pub mod stage;

use bc_core::systems::input::PlayerControls;
use bc_core::types::{BotGroupConfig, MapItemType, RawStageConfig, TankLevel};
use bevy::prelude::*;

use crate::render::ui::{PopupKey, PopupState, TextInput, TextInputAction, TextKey};
use crate::screens::pause::MenuKey;
use crate::screens::route::EditorView;
use crate::screens::title::{HelpRow, HelpSection, HelpState};

pub use stage::{
    default_bots, editor_to_raw, empty_editor_stage, item_letter, raw_to_editor, serialize_item,
    tank_level_from_name, tank_level_name, EditorError, EditorStage, MapItem, MAX_BOT_GROUPS,
};

/// Number of blocks per field axis.
pub const BLOCKS: usize = 13;
/// Number of configurable fields: name, difficulty, four bot levels and counts.
pub const CONFIG_FIELDS: usize = 10;
/// Bottom menu labels.
pub const MENU_ITEMS: [&str; 4] = ["config", "map", "save", "back"];
/// X positions of the bottom menu items.
pub const MENU_X: [i32; 4] = [8, 64, 160, 200];
/// Y of the bottom menu items.
pub const MENU_Y: i32 = 216;
/// Initial map focus: the center block.
pub const MAP_CENTER: usize = (BLOCKS / 2) * BLOCKS + BLOCKS / 2;
/// Brush order of the tools column.
pub const TOOLS: [MapItemType; 7] = [
    MapItemType::Empty,
    MapItemType::Brick,
    MapItemType::Steel,
    MapItemType::River,
    MapItemType::Snow,
    MapItemType::Forest,
    MapItemType::Eagle,
];
/// Y positions of the brush icons.
pub const TOOL_Y: [i32; 7] = [16, 40, 64, 88, 112, 136, 160];
/// X of the tools column.
pub const TOOLS_X: i32 = 208;
/// Quadrant bits in top-left, top-right, bottom-left, bottom-right order.
pub const QUADRANTS: [u8; 4] = [0b0001, 0b0010, 0b0100, 0b1000];

/// Offset of a quadrant inside the 16x16 block.
pub fn quadrant_offset(bit: u8) -> (i32, i32) {
    (
        if bit & 0b1010 != 0 { 8 } else { 0 },
        if bit & 0b1100 != 0 { 8 } else { 0 },
    )
}

/// Y of a brush in the tools column.
pub fn tool_y(tool: MapItemType) -> i32 {
    TOOLS
        .iter()
        .position(|candidate| *candidate == tool)
        .map_or(0, |index| TOOL_Y[index])
}

/// Focus target inside the brick/steel shape editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeTarget {
    /// One quadrant bit.
    Quadrant(u8),
    /// The `f` restore button.
    Fill,
}

/// Keyboard focus of the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// A map block.
    Map {
        /// Block index.
        t: usize,
    },
    /// The tools column.
    Tools {
        /// Focused brush.
        tool: MapItemType,
    },
    /// The shape editor.
    Shape {
        /// Focused target.
        target: ShapeTarget,
    },
    /// A config field.
    Config {
        /// Field index.
        field: usize,
    },
    /// The bottom menu.
    Menu {
        /// Menu index.
        index: usize,
    },
}

/// Action requested by a key press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorAction {
    /// Nothing to do.
    #[default]
    None,
    /// Switch the editor view.
    Navigate(EditorView),
    /// Run the save flow.
    Save,
    /// Store the content and leave the editor.
    Back,
}

/// Confirmation asked by the save flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmKind {
    /// A custom stage with the same name exists.
    Override,
    /// The total bot count is not 20.
    BotCount,
}

/// One step of the save validation sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveStep {
    /// Stop and show an alert; `go_config` switches to the config view.
    Alert {
        /// Message shown in the popup.
        message: String,
        /// Whether the editor must switch to the config view.
        go_config: bool,
    },
    /// Ask before continuing.
    Confirm {
        /// Message shown in the popup.
        message: String,
        /// What the answer decides.
        kind: ConfirmKind,
    },
    /// Every check passed; save the stage.
    Ready,
}

/// Full editor state of one visit.
pub struct Editor {
    /// View of the route.
    pub view: EditorView,
    /// Stage being edited.
    pub stage: EditorStage,
    /// Active brush.
    pub item_type: MapItemType,
    /// Quadrant mask of the brick brush.
    pub brick_hex: u8,
    /// Quadrant mask of the steel brush.
    pub steel_hex: u8,
    /// Block under the pointer.
    pub hovered: Option<usize>,
    /// Keyboard focus, persisted across view switches.
    pub focus: Focus,
    /// Whether the name input owns the keys.
    pub editing_name: bool,
    /// Whether the confirm key is held for continuous painting.
    pub painting: bool,
    /// Whether a mouse press is armed.
    pub pressed: bool,
    /// Last focused map block, restored on return to the map.
    pub last_map_block: usize,
    /// Open alert or confirm popup.
    pub popup: PopupState,
    /// Open help overlay.
    pub help: HelpState,
    /// Local player controls, read once at editor start.
    pub controls: Vec<PlayerControls>,
    /// Name field widget.
    pub name_input: TextInput,
}

impl Editor {
    /// Creates the editor for a view from the stored content, if any.
    pub fn new(
        view: EditorView,
        content: Option<&RawStageConfig>,
        controls: Vec<PlayerControls>,
    ) -> Result<Self, EditorError> {
        let stage = match content {
            Some(raw) => raw_to_editor(raw)?,
            None => empty_editor_stage(),
        };
        let focus = if view == EditorView::Map {
            Focus::Map { t: MAP_CENTER }
        } else {
            Focus::Config { field: 0 }
        };
        let mut name_input = TextInput::new(104, 16, 12);
        name_input.value = stage.name.clone();
        bevy::log::debug!(
            view = ?view,
            name = %stage.name,
            "editor created"
        );
        Ok(Self {
            view,
            stage,
            item_type: MapItemType::Empty,
            brick_hex: 0xf,
            steel_hex: 0xf,
            hovered: None,
            focus,
            editing_name: false,
            painting: false,
            pressed: false,
            last_map_block: MAP_CENTER,
            popup: PopupState::default(),
            help: HelpState::default(),
            controls,
            name_input,
        })
    }

    /// Raw stage of the current state, also used as the live preview.
    pub fn raw(&self) -> RawStageConfig {
        editor_to_raw(&self.stage)
    }

    /// Payload of a successful save.
    pub fn save_payload(&self) -> RawStageConfig {
        RawStageConfig {
            custom: true,
            ..self.raw()
        }
    }

    /// Focus normalized for the current view and brush, without side effects.
    pub fn normalized_focus(&self) -> Focus {
        let mut current = self.focus;
        if self.view == EditorView::Map {
            if let Focus::Config { .. } = current {
                current = Focus::Map {
                    t: self.last_map_block,
                };
            }
        }
        if self.view == EditorView::Config
            && matches!(
                current,
                Focus::Map { .. } | Focus::Tools { .. } | Focus::Shape { .. }
            )
        {
            current = Focus::Config { field: 0 };
        }
        if let Focus::Shape { .. } = current {
            if self.item_type != MapItemType::Brick && self.item_type != MapItemType::Steel {
                current = Focus::Tools {
                    tool: self.item_type,
                };
            }
        }
        current
    }

    /// Focus normalized for the current view, remembering the map block.
    pub fn current_focus(&mut self) -> Focus {
        let current = self.normalized_focus();
        if let Focus::Map { t } = current {
            self.last_map_block = t;
        }
        current
    }

    /// Focus of the bottom menu for the current view.
    fn menu_focus(&self) -> Focus {
        Focus::Menu {
            index: if self.view == EditorView::Map { 1 } else { 0 },
        }
    }

    /// Whether painting is allowed: map view, no popup and no help overlay.
    pub fn can_paint(&self) -> bool {
        self.view == EditorView::Map && !self.popup.is_open() && !self.help.is_open()
    }

    /// Whether the help overlay can open.
    pub fn help_enabled(&self) -> bool {
        !self.popup.is_open() && !self.editing_name
    }

    /// Help sections of the editor.
    pub fn help_sections(&self) -> Vec<Vec<HelpSection>> {
        vec![vec![HelpSection {
            title: None,
            rows: vec![
                HelpRow {
                    keys: "direction",
                    action: "move",
                },
                HelpRow {
                    keys: "fire",
                    action: "paint / ok",
                },
                HelpRow {
                    keys: "1-7",
                    action: "brush",
                },
                HelpRow {
                    keys: "right",
                    action: "edit shape",
                },
                HelpRow {
                    keys: "left/right",
                    action: "adjust",
                },
                HelpRow {
                    keys: "esc",
                    action: "back",
                },
            ],
        }]]
    }

    /// Applies one menu key to the editor.
    ///
    /// While a popup is open the popup owns the key; while the name is being
    /// edited the adapter routes keys to [`Editor::handle_name_key`] instead.
    pub fn handle_key(&mut self, key: MenuKey) -> EditorAction {
        if self.popup.is_open() {
            self.popup.handle_key(popup_key(key));
            return EditorAction::None;
        }
        let current = self.current_focus();
        match current {
            Focus::Map { t } => self.on_map_key(key, t),
            Focus::Tools { tool } => self.on_tools_key(key, tool),
            Focus::Shape { target } => self.on_shape_key(key, target),
            Focus::Config { field } => self.on_config_key(key, field),
            Focus::Menu { index } => self.on_menu_key(key, index),
        }
    }

    /// Keys while the name input is focused; every key is consumed.
    pub fn handle_name_key(&mut self, key: TextKey) {
        match self.name_input.handle_key(key) {
            Some(TextInputAction::Changed(value)) => self.stage.name = value,
            Some(TextInputAction::FocusChanged(focused)) => {
                self.editing_name = focused;
                if !focused {
                    self.stage.name = self.name_input.value.clone();
                }
            }
            None => {}
        }
    }

    /// Starts editing the stage name.
    pub fn begin_name_edit(&mut self) {
        self.name_input.value = self.stage.name.clone();
        self.name_input.focus();
        self.editing_name = true;
        bevy::log::debug!("stage name editing started");
    }

    /// Paints one block with the active brush.
    pub fn paint(&mut self, block: Option<usize>) {
        let Some(t) = block else {
            return;
        };
        let item = match self.item_type {
            MapItemType::Brick => MapItem {
                kind: MapItemType::Brick,
                hex: self.brick_hex,
            },
            MapItemType::Steel => MapItem {
                kind: MapItemType::Steel,
                hex: self.steel_hex,
            },
            kind => MapItem { kind, hex: 0xf },
        };
        if self.stage.items[t] == item {
            return;
        }
        if item.kind == MapItemType::Eagle {
            for existing in &mut self.stage.items {
                if existing.kind == MapItemType::Eagle {
                    *existing = MapItem::EMPTY;
                }
            }
        }
        self.stage.items[t] = item;
        bevy::log::trace!(block = t, kind = ?item.kind, "editor block painted");
    }

    /// Mouse press: arms painting on a valid block.
    pub fn pointer_down(&mut self, block: Option<usize>) {
        if self.can_paint() && block.is_some() {
            self.pressed = true;
        }
    }

    /// Mouse move: updates the hover and paints while armed.
    pub fn pointer_move(&mut self, block: Option<usize>) {
        if block != self.hovered {
            self.hovered = block;
        }
        if self.can_paint() && self.pressed {
            self.paint(block);
        }
    }

    /// Mouse release: paints the release block when armed and disarms.
    pub fn pointer_up(&mut self, block: Option<usize>) {
        let pressed = self.pressed;
        self.pressed = false;
        if self.can_paint() && pressed {
            self.paint(block);
        }
    }

    /// Mouse leave: disarms and clears the hover.
    pub fn pointer_leave(&mut self) {
        self.pressed = false;
        self.hovered = None;
    }

    /// Number-key brush shortcut, 1-7; returns whether it was applied.
    pub fn number_brush(&mut self, digit: u8) -> bool {
        if self.view != EditorView::Map || self.popup.is_open() {
            return false;
        }
        let Some(tool) = (digit as usize)
            .checked_sub(1)
            .and_then(|index| TOOLS.get(index))
        else {
            return false;
        };
        self.item_type = *tool;
        true
    }

    /// Ends continuous painting when the confirm key is released.
    pub fn release_confirm(&mut self) {
        self.painting = false;
    }

    /// Save validation sequence, in order; stops at the first alert.
    pub fn save_steps(&self, builtin_names: &[String], custom_names: &[String]) -> Vec<SaveStep> {
        if self.stage.name.is_empty() {
            return vec![SaveStep::Alert {
                message: String::from("Please enter stage name."),
                go_config: true,
            }];
        }
        let raw = self.raw();
        if builtin_names.contains(&raw.name) {
            return vec![SaveStep::Alert {
                message: format!("Stage {} already exists.", raw.name),
                go_config: false,
            }];
        }
        if self.stage.total_bots() == 0 {
            return vec![SaveStep::Alert {
                message: String::from("no bot."),
                go_config: false,
            }];
        }
        if !self.stage.has_eagle() {
            return vec![SaveStep::Alert {
                message: String::from("no eagle."),
                go_config: false,
            }];
        }
        let mut steps = Vec::new();
        if custom_names.contains(&raw.name) {
            steps.push(SaveStep::Confirm {
                message: String::from("Override existing custom stage. Continue?"),
                kind: ConfirmKind::Override,
            });
        }
        if self.stage.total_bots() != 20 {
            steps.push(SaveStep::Confirm {
                message: String::from("total bot count is not 20. continue?"),
                kind: ConfirmKind::BotCount,
            });
        }
        steps.push(SaveStep::Ready);
        steps
    }

    /// Toggles a quadrant of the active brush mask, or restores all four.
    pub fn toggle_shape(&mut self, target: ShapeTarget) {
        let hex = if self.item_type == MapItemType::Brick {
            &mut self.brick_hex
        } else {
            &mut self.steel_hex
        };
        match target {
            ShapeTarget::Fill => *hex = 0xf,
            ShapeTarget::Quadrant(bit) => *hex ^= bit,
        }
    }

    /// Adjusts one config field by a delta.
    pub fn adjust_config(&mut self, field: usize, delta: i32) {
        match field {
            1 => {
                let difficulty = self.stage.difficulty as i32 + delta;
                if (1..=4).contains(&difficulty) {
                    self.stage.difficulty = difficulty as u8;
                }
            }
            2..=9 => {
                let index = (field - 2) / 2;
                let Some(group) = self.stage.bots.get_mut(index) else {
                    return;
                };
                if field.is_multiple_of(2) {
                    let level = TankLevel::ALL
                        .iter()
                        .position(|candidate| *candidate == group.tank_level)
                        .unwrap_or(0) as i32
                        + delta;
                    if let Some(level) = TankLevel::ALL.get(level as usize) {
                        group.tank_level = *level;
                    }
                } else {
                    let count = group.count as i32 + delta;
                    if (0..=99).contains(&count) {
                        group.count = count as u32;
                    }
                }
            }
            _ => {}
        }
    }

    /// Updates one bot group.
    pub fn update_bot(&mut self, index: usize, patch: impl FnOnce(&mut BotGroupConfig)) {
        if let Some(group) = self.stage.bots.get_mut(index) {
            patch(group);
        }
    }

    /// Arrow and menu navigation inside the map.
    fn on_map_key(&mut self, key: MenuKey, t: usize) -> EditorAction {
        let row = t / BLOCKS;
        let col = t % BLOCKS;
        let mut next = t;
        match key {
            MenuKey::Left if col > 0 => next = t - 1,
            MenuKey::Up if row > 0 => next = t - BLOCKS,
            MenuKey::Right => {
                if col == BLOCKS - 1 {
                    self.focus = Focus::Tools {
                        tool: self.item_type,
                    };
                    return EditorAction::None;
                }
                next = t + 1;
            }
            MenuKey::Down => {
                if row == BLOCKS - 1 {
                    self.focus = self.menu_focus();
                    return EditorAction::None;
                }
                next = t + BLOCKS;
            }
            MenuKey::Confirm => {
                self.painting = true;
                self.paint(Some(t));
                return EditorAction::None;
            }
            MenuKey::Back => return EditorAction::Back,
            _ => {}
        }
        if self.painting {
            self.paint(Some(next));
        }
        self.focus = Focus::Map { t: next };
        EditorAction::None
    }

    /// Up/down inside the tools column, right to the shape editor, left back.
    fn on_tools_key(&mut self, key: MenuKey, tool: MapItemType) -> EditorAction {
        let index = TOOLS
            .iter()
            .position(|candidate| *candidate == tool)
            .unwrap_or(0);
        let select = |editor: &mut Self, next: MapItemType| {
            editor.item_type = next;
            editor.focus = Focus::Tools { tool: next };
        };
        match key {
            MenuKey::Up if index > 0 => select(self, TOOLS[index - 1]),
            MenuKey::Down if index < TOOLS.len() - 1 => select(self, TOOLS[index + 1]),
            MenuKey::Down => self.focus = self.menu_focus(),
            MenuKey::Right if tool == MapItemType::Brick || tool == MapItemType::Steel => {
                self.focus = Focus::Shape {
                    target: ShapeTarget::Quadrant(QUADRANTS[0]),
                };
            }
            MenuKey::Left | MenuKey::Confirm | MenuKey::Back => {
                self.focus = Focus::Map {
                    t: self.last_map_block,
                };
            }
            _ => {}
        }
        EditorAction::None
    }

    /// Navigation of the 2x2 quadrant pad plus the `f` restore button.
    fn on_shape_key(&mut self, key: MenuKey, target: ShapeTarget) -> EditorAction {
        if key == MenuKey::Confirm {
            self.toggle_shape(target);
            return EditorAction::None;
        }
        if key == MenuKey::Back {
            self.focus = Focus::Tools {
                tool: self.item_type,
            };
            return EditorAction::None;
        }
        let quadrant = match target {
            ShapeTarget::Fill => {
                if key == MenuKey::Left {
                    self.focus = Focus::Shape {
                        target: ShapeTarget::Quadrant(0b0010),
                    };
                }
                return EditorAction::None;
            }
            ShapeTarget::Quadrant(bit) => bit,
        };
        let right = quadrant & 0b1010 != 0;
        let bottom = quadrant & 0b1100 != 0;
        let next = match key {
            MenuKey::Left if right => Some(ShapeTarget::Quadrant(quadrant >> 1)),
            MenuKey::Left => {
                self.focus = Focus::Tools {
                    tool: self.item_type,
                };
                None
            }
            MenuKey::Right if right => Some(ShapeTarget::Fill),
            MenuKey::Right => Some(ShapeTarget::Quadrant(quadrant << 1)),
            MenuKey::Up if bottom => Some(ShapeTarget::Quadrant(quadrant >> 2)),
            MenuKey::Down if !bottom => Some(ShapeTarget::Quadrant(quadrant << 2)),
            _ => None,
        };
        if let Some(next) = next {
            self.focus = Focus::Shape { target: next };
        }
        EditorAction::None
    }

    /// Field navigation and left/right adjustments of the config view.
    fn on_config_key(&mut self, key: MenuKey, field: usize) -> EditorAction {
        match key {
            MenuKey::Up if field > 0 => self.focus = Focus::Config { field: field - 1 },
            MenuKey::Down if field < CONFIG_FIELDS - 1 => {
                self.focus = Focus::Config { field: field + 1 };
            }
            MenuKey::Down => self.focus = self.menu_focus(),
            MenuKey::Left => self.adjust_config(field, -1),
            MenuKey::Right => self.adjust_config(field, 1),
            MenuKey::Confirm if field == 0 => self.begin_name_edit(),
            MenuKey::Back => return EditorAction::Back,
            _ => {}
        }
        EditorAction::None
    }

    /// Bottom menu navigation and activation.
    fn on_menu_key(&mut self, key: MenuKey, index: usize) -> EditorAction {
        match key {
            MenuKey::Left => {
                self.focus = Focus::Menu {
                    index: index.saturating_sub(1),
                };
            }
            MenuKey::Right => {
                self.focus = Focus::Menu {
                    index: (index + 1).min(MENU_ITEMS.len() - 1),
                };
            }
            MenuKey::Up => {
                self.focus = if self.view == EditorView::Map {
                    Focus::Map {
                        t: self.last_map_block,
                    }
                } else {
                    Focus::Config {
                        field: CONFIG_FIELDS - 1,
                    }
                };
            }
            MenuKey::Confirm => match index {
                0 => return EditorAction::Navigate(EditorView::Config),
                1 => return EditorAction::Navigate(EditorView::Map),
                2 => return EditorAction::Save,
                _ => return EditorAction::Back,
            },
            MenuKey::Back => return EditorAction::Back,
            _ => {}
        }
        EditorAction::None
    }
}

/// Maps a menu key to the popup key.
pub fn popup_key(key: MenuKey) -> PopupKey {
    match key {
        MenuKey::Up => PopupKey::Up,
        MenuKey::Down => PopupKey::Down,
        MenuKey::Left => PopupKey::Left,
        MenuKey::Right => PopupKey::Right,
        MenuKey::Confirm => PopupKey::Confirm,
        MenuKey::Back => PopupKey::Back,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/editor/mod.rs"]
mod tests;
