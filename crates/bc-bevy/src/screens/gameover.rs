//! Game-over screen model: destinations, texts, score lines and blink rules.

use crate::screens::route::Route;
use crate::store::{format_score, LastGame};

/// Labels of the player score lines.
const PLAYER_LABELS: [&str; 2] = ["Ⅰp-", "Ⅱp-"];

/// Blink period of the new-hi-score label in milliseconds.
pub const BLINK_PERIOD: f64 = 500.0;

/// One line of the score column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreLine {
    /// Line text.
    pub text: String,
    /// Whether the line gets a red `cpu` marker.
    pub cpu: bool,
}

/// Key handled by the game-over screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameOverKey {
    /// Confirm: restart or return to the title.
    Confirm,
    /// Escape: return to the title.
    Back,
}

/// Route after a key: confirm goes back to the choose screen of the ended
/// stage unless the run was cleared, back always goes to the title.
pub fn key_route(key: GameOverKey, last_game: &LastGame, multi: bool) -> Route {
    match key {
        GameOverKey::Back => Route::Title,
        GameOverKey::Confirm if last_game.result.cleared => Route::Title,
        GameOverKey::Confirm => Route::ChooseStage {
            stage_name: Some(last_game.result.stage_name.clone()),
            multi,
        },
    }
}

/// Title lines: `game`/`over` when not cleared, `congratulations` when cleared.
pub fn title_lines(cleared: bool) -> Vec<&'static str> {
    if cleared {
        vec!["congratulations"]
    } else {
        vec!["game", "over"]
    }
}

/// Gray subtitle under the title.
pub fn subtitle(cleared: bool, stage_name: &str) -> String {
    if cleared {
        String::from("all stages cleared")
    } else {
        format!("stage {stage_name}")
    }
}

/// Green hint at the bottom.
pub fn hint(cleared: bool) -> &'static str {
    if cleared {
        "press R to title"
    } else {
        "press R to restart"
    }
}

/// Horizontal centering on the screen center (x = 128), half scale included.
///
/// Each glyph is 8 px wide, so the offset is 4 px per character and scale.
pub fn center_x(text: &str, scale: f64) -> i32 {
    (128.0 - text.chars().count() as f64 * 4.0 * scale).round() as i32
}

/// Score column: one line per player with a cpu marker, then the hi-score.
pub fn score_lines(scores: &[u32], autopilot: &[bool], hi_score: u32) -> Vec<ScoreLine> {
    let mut lines: Vec<ScoreLine> = scores
        .iter()
        .enumerate()
        .map(|(index, score)| ScoreLine {
            text: format!(
                "{}{}",
                PLAYER_LABELS.get(index).copied().unwrap_or(""),
                format_score(*score)
            ),
            cpu: autopilot.get(index).copied().unwrap_or(false),
        })
        .collect();
    lines.push(ScoreLine {
        text: format!("HI-{}", format_score(hi_score)),
        cpu: false,
    });
    lines
}

/// X position of a line's cpu marker: one character after the text.
pub fn cpu_x(line_x: i32, text: &str) -> i32 {
    line_x + (text.chars().count() as i32 + 1) * 8
}

/// Whether the blinking new-hi-score label is visible at a time.
pub fn new_hi_score_visible(new_hi_score: bool, time: f64) -> bool {
    new_hi_score && ((time / BLINK_PERIOD).floor() as i64).rem_euclid(2) == 0
}

/// Y position of the new-hi-score label: below the score column.
pub fn new_hi_score_y(line_count: usize) -> i32 {
    136 + line_count as i32 * 12 + 4
}

#[cfg(test)]
#[path = "../../tests/unit/gameover.rs"]
mod tests;
