//! Options screen model: cursor rows, navigation, key capture and hints.

use bc_core::systems::input::KeyCode;

use crate::input::{Action, Bindings};

/// Cursor rows of the options screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsRow {
    /// One of the five rebindable actions.
    Action(Action),
    /// Autopilot toggle.
    Autopilot,
    /// Restore the default bindings.
    Reset,
    /// Leave the screen.
    Back,
}

impl OptionsRow {
    /// Every row in cursor order.
    pub const ALL: [Self; 8] = [
        Self::Action(Action::Up),
        Self::Action(Action::Down),
        Self::Action(Action::Left),
        Self::Action(Action::Right),
        Self::Action(Action::Fire),
        Self::Autopilot,
        Self::Reset,
        Self::Back,
    ];

    /// Top of the row in screen pixels.
    pub fn y(self) -> i32 {
        match self {
            Self::Action(action) => 72 + 20 * action.index() as i32,
            Self::Autopilot => 172,
            Self::Reset => 192,
            Self::Back => 208,
        }
    }
}

/// Key capture state.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CaptureState {
    /// No capture active.
    #[default]
    Idle,
    /// The next key becomes the binding of this player and action.
    Capturing {
        /// Player index.
        player: usize,
        /// Action to rebind.
        action: Action,
    },
}

/// Result of a key during capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureResult {
    /// The key became the new binding.
    Bound(KeyCode),
    /// Capture was cancelled by the reserved key.
    Cancelled,
    /// No capture was active.
    Ignored,
}

/// Outcome of activating a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsOutcome {
    /// A key capture started.
    Capture,
    /// The screen should leave to the title.
    Back,
    /// A value changed in place (autopilot or bindings).
    Changed,
}

/// Options screen state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionsMenu {
    row: usize,
    column: usize,
    capture: CaptureState,
}

impl Default for OptionsMenu {
    fn default() -> Self {
        Self {
            row: 0,
            column: 0,
            capture: CaptureState::Idle,
        }
    }
}

impl OptionsMenu {
    /// The cursor row.
    pub fn row(&self) -> OptionsRow {
        OptionsRow::ALL[self.row]
    }

    /// Selected column: 0 for player 1, 1 for player 2.
    pub fn column(&self) -> usize {
        self.column
    }

    /// The capture state.
    pub fn capture(&self) -> CaptureState {
        self.capture
    }

    /// Whether a key is awaited.
    pub fn is_capturing(&self) -> bool {
        matches!(self.capture, CaptureState::Capturing { .. })
    }

    /// Moves the cursor up, wrapping.
    pub fn move_up(&mut self) {
        self.row = (self.row + OptionsRow::ALL.len() - 1) % OptionsRow::ALL.len();
    }

    /// Moves the cursor down, wrapping.
    pub fn move_down(&mut self) {
        self.row = (self.row + 1) % OptionsRow::ALL.len();
    }

    /// Left key: flips the column on action rows, the autopilot value on its
    /// row, and the column anywhere else.
    pub fn move_left(&mut self, autopilot: &mut bool) {
        self.toggle(autopilot);
    }

    /// Right key, same rule as left (the original toggles).
    pub fn move_right(&mut self, autopilot: &mut bool) {
        self.toggle(autopilot);
    }

    /// Flips the column or the autopilot value.
    fn toggle(&mut self, autopilot: &mut bool) {
        match self.row() {
            OptionsRow::Autopilot => *autopilot = !*autopilot,
            _ => self.column = 1 - self.column,
        }
    }

    /// Activates the cursor row.
    pub fn confirm(&mut self, bindings: &mut Bindings, autopilot: &mut bool) -> OptionsOutcome {
        match self.row() {
            OptionsRow::Action(action) => {
                self.capture = CaptureState::Capturing {
                    player: self.column,
                    action,
                };
                OptionsOutcome::Capture
            }
            OptionsRow::Autopilot => {
                *autopilot = !*autopilot;
                OptionsOutcome::Changed
            }
            OptionsRow::Reset => {
                bindings.reset();
                OptionsOutcome::Changed
            }
            OptionsRow::Back => OptionsOutcome::Back,
        }
    }

    /// Consumes a key while capturing.
    ///
    /// The reserved key (Escape) cancels without changing a binding; any other
    /// key becomes the binding, including keys already bound elsewhere.
    pub fn capture_key(
        &mut self,
        code: KeyCode,
        bindings: &mut Bindings,
        reserved: KeyCode,
    ) -> CaptureResult {
        let CaptureState::Capturing { player, action } = self.capture else {
            return CaptureResult::Ignored;
        };
        self.capture = CaptureState::Idle;
        if code == reserved {
            return CaptureResult::Cancelled;
        }
        bindings.set(player, action, code);
        CaptureResult::Bound(code)
    }

    /// Context hint at the bottom of the screen.
    pub fn hint(&self) -> Option<String> {
        match self.capture {
            CaptureState::Capturing { player, action } => Some(format!(
                "press new key for {} {}  esc cancel",
                if player == 0 { "Ⅰp" } else { "Ⅱp" },
                action.label()
            )),
            CaptureState::Idle => match self.row() {
                OptionsRow::Autopilot => Some(String::from("cpu drives players who stay idle")),
                _ => None,
            },
        }
    }
}

impl OptionsMenu {
    /// Cursor position of the current row in screen pixels.
    pub fn cursor(&self) -> (i32, i32) {
        match self.row() {
            OptionsRow::Action(action) => (
                if self.column == 0 { 112 - 12 } else { 176 - 12 },
                72 + 20 * action.index() as i32,
            ),
            OptionsRow::Autopilot => (120 - 12, 172),
            OptionsRow::Reset => (32 - 12, 192),
            OptionsRow::Back => (32 - 12, 208),
        }
    }

    /// Moves the cursor on hover; ignored while capturing.
    pub fn hover(&mut self, row: OptionsRow, column: usize) {
        if self.is_capturing() {
            return;
        }
        if let Some(index) = OptionsRow::ALL
            .iter()
            .position(|candidate| *candidate == row)
        {
            self.row = index;
        }
        if matches!(row, OptionsRow::Action(_)) {
            self.column = column.min(1);
        }
    }

    /// Clicks a cell.
    ///
    /// An action cell retargets a capture even while one is active; the other
    /// rows perform their action directly.
    pub fn click(
        &mut self,
        row: OptionsRow,
        column: usize,
        bindings: &mut Bindings,
        autopilot: &mut bool,
    ) -> OptionsOutcome {
        match row {
            OptionsRow::Action(action) => {
                self.row = OptionsRow::ALL
                    .iter()
                    .position(|candidate| *candidate == row)
                    .unwrap_or(0);
                self.column = column.min(1);
                self.capture = CaptureState::Capturing {
                    player: self.column,
                    action,
                };
                OptionsOutcome::Capture
            }
            OptionsRow::Autopilot => {
                *autopilot = !*autopilot;
                OptionsOutcome::Changed
            }
            OptionsRow::Reset => {
                bindings.reset();
                OptionsOutcome::Changed
            }
            OptionsRow::Back => OptionsOutcome::Back,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/options.rs"]
mod tests;
