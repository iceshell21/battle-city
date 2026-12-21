//! Choose-stage screen model: carousel arithmetic and navigation semantics.

use crate::screens::route::{Route, RouteHistory};

/// Position of a stage inside the stage sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carousel {
    index: usize,
    count: usize,
}

impl Carousel {
    /// Creates a carousel over `count` stages at `index` (clamped).
    pub fn new(index: usize, count: usize) -> Self {
        let index = if count == 0 { 0 } else { index.min(count - 1) };
        Self { index, count }
    }

    /// Index of the current stage.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Number of stages.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Previous stage, `None` on the first one.
    pub fn previous(&self) -> Option<usize> {
        self.index.checked_sub(1)
    }

    /// Next stage, `None` on the last one.
    pub fn next(&self) -> Option<usize> {
        (self.index + 1 < self.count).then_some(self.index + 1)
    }

    /// Moves one stage left; false when already at the first stage.
    pub fn move_left(&mut self) -> bool {
        match self.previous() {
            Some(index) => {
                self.index = index;
                true
            }
            None => false,
        }
    }

    /// Moves one stage right; false when already at the last stage.
    pub fn move_right(&mut self) -> bool {
        match self.next() {
            Some(index) => {
                self.index = index;
                true
            }
            None => false,
        }
    }
}

/// Choose-stage screen state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChooseStage {
    stages: Vec<String>,
    carousel: Carousel,
    multi: bool,
}

impl ChooseStage {
    /// Creates the screen at a stage name.
    ///
    /// The route validation guarantees that the name exists; an unknown name
    /// falls back to the first stage.
    pub fn new(stages: Vec<String>, stage_name: &str, multi: bool) -> Self {
        let index = stages
            .iter()
            .position(|name| name == stage_name)
            .unwrap_or(0);
        let carousel = Carousel::new(index, stages.len());
        Self {
            stages,
            carousel,
            multi,
        }
    }

    /// The carousel position.
    pub fn carousel(&self) -> Carousel {
        self.carousel
    }

    /// Whether the two-player mode is selected.
    pub fn multi(&self) -> bool {
        self.multi
    }

    /// Name of the current stage.
    pub fn current(&self) -> Option<&str> {
        self.stages.get(self.carousel.index()).map(String::as_str)
    }

    /// Label of the current stage.
    pub fn label(&self) -> String {
        format!("stage {}", self.current().unwrap_or(""))
    }

    /// Route of the current stage's battle.
    pub fn battle_route(&self) -> Option<Route> {
        self.current().map(|name| Route::Battle {
            stage_name: Some(name.to_string()),
            multi: self.multi,
        })
    }

    /// Moves one stage left and replaces the current history entry.
    pub fn move_left(&mut self, history: &mut RouteHistory) -> bool {
        let moved = self.carousel.move_left();
        if moved {
            self.sync_route(history);
        }
        moved
    }

    /// Moves one stage right and replaces the current history entry.
    pub fn move_right(&mut self, history: &mut RouteHistory) -> bool {
        let moved = self.carousel.move_right();
        if moved {
            self.sync_route(history);
        }
        moved
    }

    /// Replaces the current entry with the carousel position.
    ///
    /// Carousel moves use replace, so back from the screen returns to where it
    /// was opened rather than walking the previewed stages.
    pub fn sync_route(&self, history: &mut RouteHistory) {
        if let Some(name) = self.current() {
            history.replace(Route::ChooseStage {
                stage_name: Some(name.to_string()),
                multi: self.multi,
            });
        }
    }

    /// Pushes the battle route of the current stage.
    pub fn play(&self, history: &mut RouteHistory) {
        if let Some(route) = self.battle_route() {
            history.push(route);
        }
    }

    /// Replaces the current entry with the title.
    pub fn back(&self, history: &mut RouteHistory) {
        history.replace(Route::Title);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/choose.rs"]
mod tests;
