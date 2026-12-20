//! Title screen model: menu choices, navigation, score line and the options
//! shortcut rule.

use bc_core::constants::BLOCK_SIZE;
use bc_core::systems::input::KeyCode;
use bevy::prelude::*;

use crate::input::Bindings;
use crate::render::draw::PixelCanvas;
use crate::render::text::draw_text;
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

#[cfg(test)]
#[path = "../../tests/unit/title.rs"]
mod tests;
