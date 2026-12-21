//! Choose-stage screen model: carousel arithmetic and navigation semantics.

use bevy::prelude::*;

use crate::render::draw::PixelCanvas;
use crate::render::text::draw_text;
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

/// On-screen button of the choose-stage screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChooseButton {
    /// Previous stage.
    Prev,
    /// Next stage.
    Next,
    /// Start the battle.
    Play,
    /// Back to the title.
    Back,
}

impl ChooseButton {
    /// Every button in row order.
    pub const ALL: [Self; 4] = [Self::Prev, Self::Next, Self::Play, Self::Back];

    /// Label of the button.
    pub fn label(self) -> &'static str {
        match self {
            Self::Prev => "prev",
            Self::Next => "next",
            Self::Play => "play",
            Self::Back => "back",
        }
    }

    /// Top-left of the label in screen pixels.
    pub fn position(self) -> (i32, i32) {
        let x = match self {
            Self::Prev => 0,
            Self::Next => 48,
            Self::Play => 96,
            Self::Back => 144,
        };
        (40 + x, 192)
    }

    /// Whether the button is enabled at a carousel position.
    pub fn enabled(self, carousel: Carousel) -> bool {
        match self {
            Self::Prev => carousel.previous().is_some(),
            Self::Next => carousel.next().is_some(),
            Self::Play | Self::Back => true,
        }
    }
}

/// Button whose expanded hit area contains a point, if any.
///
/// The hit area is the label expanded by a quarter block horizontally and an
/// eighth block vertically, like the text buttons.
pub fn button_at(x: i32, y: i32) -> Option<ChooseButton> {
    ChooseButton::ALL.into_iter().find(|button| {
        let (bx, by) = button.position();
        let width = crate::render::text::text_width(button.label());
        (bx - 4..bx + width + 4).contains(&x) && (by - 2..by + 10).contains(&y)
    })
}

/// Renders the choose-stage screen.
///
/// `previews` are the stage preview images indexed like the stages; a missing
/// entry draws nothing.
pub fn render_choose_stage(screen: &ChooseStage, previews: &[Option<PixelCanvas>]) -> PixelCanvas {
    let mut canvas = PixelCanvas::new(256, 240);
    canvas.rect(0, 0, 256, 240, Color::srgb_u8(0x33, 0x33, 0x33));
    draw_text(&mut canvas, "choose stage:", 8, 8, Color::WHITE);
    let carousel = screen.carousel();
    draw_preview(&mut canvas, previews, carousel.previous(), 12, 70, 4);
    draw_preview(&mut canvas, previews, Some(carousel.index()), 76, 44, 2);
    draw_preview(&mut canvas, previews, carousel.next(), 192, 70, 4);
    draw_text(&mut canvas, &screen.label(), 104, 156, Color::WHITE);
    for button in ChooseButton::ALL {
        let (x, y) = button.position();
        let color = match button {
            ChooseButton::Play => Color::srgb_u8(0x96, 0xd3, 0x32),
            _ if button.enabled(carousel) => Color::WHITE,
            _ => Color::srgb_u8(0x77, 0x77, 0x77),
        };
        draw_text(&mut canvas, button.label(), x, y, color);
    }
    draw_text(&mut canvas, "?", 240, 228, Color::WHITE);
    bevy::log::debug!(
        stage = screen.current().unwrap_or(""),
        "choose-stage rendered"
    );
    canvas
}

/// Blits one downscaled preview when it exists.
fn draw_preview(
    canvas: &mut PixelCanvas,
    previews: &[Option<PixelCanvas>],
    index: Option<usize>,
    x: i32,
    y: i32,
    divisor: u32,
) {
    let Some(preview) = index
        .and_then(|index| previews.get(index))
        .and_then(|entry| entry.as_ref())
    else {
        return;
    };
    canvas.blit_scaled(preview, x, y, divisor);
}

#[cfg(test)]
#[path = "../../tests/unit/choose.rs"]
mod tests;
