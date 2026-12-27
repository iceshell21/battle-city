//! Statistics overlay formatting: player columns, totals and labels.
//!
//! The left column pads numbers on the left and the right column pads on the
//! right, because the right column is aligned against the screen edge. The
//! asymmetry is deliberate and preserved.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Points per destroyed tank by level (basic, fast, power, armor).
pub const TANK_KILL_SCORE: [i32; 4] = [100, 200, 300, 400];

/// Title of a player column, `<numeral>-PLAYER` or `<numeral>-CPU`.
pub fn player_title(numeral: &str, autopilot: bool) -> String {
    format!("{numeral}-{}", if autopilot { "CPU" } else { "PLAYER" })
}

/// Sum of the four level counts; unrevealed entries count as -1.
pub fn total(counts: &[i32; 4]) -> i32 {
    counts.iter().sum()
}

/// Points of one row, unwrapped.
fn points(count: i32, level: usize) -> Option<i32> {
    if count < 0 {
        return None;
    }
    Some(count * TANK_KILL_SCORE.get(level).copied().unwrap_or(0))
}

/// Points text of the left column: four characters, left padded, blank when
/// the row is unrevealed.
pub fn left_pts(count: i32, level: usize) -> String {
    match points(count, level) {
        Some(value) => format!("{value:>4}"),
        None => String::from("    "),
    }
}

/// Points text of the right column: four characters, right padded.
pub fn right_pts(count: i32, level: usize) -> String {
    match points(count, level) {
        Some(value) => format!("{value:<4}"),
        None => String::from("    "),
    }
}

/// Count text of the left column: two characters, left padded.
pub fn left_count(count: i32) -> String {
    if count < 0 {
        String::from("  ")
    } else {
        format!("{count:>2}")
    }
}

/// Count text of the right column: two characters, right padded.
pub fn right_count(count: i32) -> String {
    if count < 0 {
        String::from("  ")
    } else {
        format!("{count:<2}")
    }
}

/// One row line of the left column: `<pts> PTS <count>`.
pub fn left_row(count: i32, level: usize) -> String {
    format!("{} PTS {}", left_pts(count, level), left_count(count))
}

/// One row line of the right column: `-> <count> PTS <pts>`.
pub fn right_row(count: i32, level: usize) -> String {
    format!("→ {} PTS {}", right_count(count), right_pts(count, level))
}

/// Total text of a column: two blanks until the reveal reaches it, then two
/// digits padded toward the column's outer edge.
pub fn total_text(value: i32, shown: bool, right_aligned: bool) -> String {
    if !shown {
        return String::from("  ");
    }
    if right_aligned {
        format!("{value:<2}")
    } else {
        format!("{value:>2}")
    }
}

/// Score text: the left column is padded to eight characters, the right
/// column is not.
pub fn score_text(score: u32, padded: bool) -> String {
    if padded {
        format!("{score:>8}")
    } else {
        score.to_string()
    }
}

use crate::render::atlas::{MissingTexture, SpriteAtlas};
use crate::render::draw::PixelCanvas;
use crate::render::text::draw_text;

/// Snapshot shown by the statistics screen.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StatisticsView {
    /// Stage name.
    pub stage_name: String,
    /// Hi-score at display time.
    pub hi_score: u32,
    /// Scores of the players.
    pub scores: Vec<u32>,
    /// Kills per player and level; -1 means unrevealed.
    pub counts: Vec<[i32; 4]>,
    /// Autopilot flag captured at the stage outcome.
    pub autopilot: Vec<bool>,
    /// Whether the total lines are revealed.
    pub show_total: bool,
}

impl StatisticsView {
    /// Converts the engine view with the live scores and hi-score.
    pub fn from_core(
        view: &bc_core::statistics::StatisticsView,
        scores: Vec<u32>,
        hi_score: u32,
    ) -> Self {
        Self {
            stage_name: view.stage_name.clone(),
            hi_score,
            scores,
            counts: view
                .counts
                .iter()
                .map(|counts| [counts.basic, counts.fast, counts.power, counts.armor])
                .collect(),
            autopilot: view.autopilot.clone(),
            show_total: view.show_total,
        }
    }
}

/// Screen offset of the statistics content group.
const CONTENT: (i32, i32) = (-8, -24);

/// Y positions of the four level rows.
const ROW_Y: [i32; 4] = [128, 152, 176, 200];

/// Level names of the row icons.
const LEVEL_NAMES: [&str; 4] = ["basic", "fast", "power", "armor"];

/// Content position of a layout coordinate.
fn at(x: i32, y: i32) -> (i32, i32) {
    (x + CONTENT.0, y + CONTENT.1)
}

/// Renders the statistics screen.
pub fn render_statistics(
    view: &StatisticsView,
    atlas: &SpriteAtlas,
) -> Result<PixelCanvas, MissingTexture> {
    let mut canvas = PixelCanvas::new(256, 240);
    canvas.rect(0, 0, 256, 240, Color::BLACK);
    let red = Color::srgb_u8(0xe4, 0x44, 0x37);
    let orange = Color::srgb_u8(0xfe, 0xac, 0x4e);
    let white = Color::WHITE;

    let (x, y) = at(72, 56);
    draw_text(&mut canvas, "hi-score", x, y, red);
    let hi = view.hi_score.to_string();
    let (x, y) = at(200 - 8 * hi.chars().count() as i32, 56);
    draw_text(&mut canvas, &hi, x, y, orange);
    let (x, y) = at(104, 72);
    draw_text(
        &mut canvas,
        &format!("stage  {}", view.stage_name),
        x,
        y,
        white,
    );

    for (player, counts) in view.counts.iter().enumerate() {
        let left = if player == 0 { 32 } else { 184 };
        let numeral = if player == 0 { "Ⅰ" } else { "Ⅱ" };
        let autopilot = view.autopilot.get(player).copied().unwrap_or(false);
        let (x, y) = at(left, 88);
        draw_text(&mut canvas, &player_title(numeral, autopilot), x, y, red);
        let (x, y) = at(left, 104);
        let score = view.scores.get(player).copied().unwrap_or(0);
        draw_text(&mut canvas, &score_text(score, player == 0), x, y, orange);
        for (level, count) in counts.iter().enumerate() {
            let (x, y) = at(left, ROW_Y[level]);
            let line = if player == 0 {
                left_row(*count, level)
            } else {
                right_row(*count, level)
            };
            draw_text(&mut canvas, &line, x, y, white);
        }
    }

    for (level, row_y) in ROW_Y.iter().enumerate() {
        let icon = atlas.canvas(&format!("tank/bot/{}/silver/0", LEVEL_NAMES[level]))?;
        let (x, y) = at(128, row_y - 5);
        canvas.blit(icon, x, y);
    }
    let (x, y) = at(104, 213);
    canvas.rect(x, y, 64, 2, white);

    let totals: Vec<i32> = view.counts.iter().map(total).collect();
    let (x, y) = at(56, 220);
    let first = total_text(totals.first().copied().unwrap_or(0), view.show_total, false);
    draw_text(&mut canvas, &format!("TOTAL {first}"), x, y, white);
    if let Some(second) = totals.get(1) {
        let (x, y) = at(160, 220);
        let text = total_text(*second, view.show_total, true);
        draw_text(&mut canvas, &format!("{text} TOTAL"), x, y, white);
    }
    bevy::log::debug!(players = view.counts.len(), "statistics rendered");
    Ok(canvas)
}

#[cfg(test)]
#[path = "../../tests/unit/statistics.rs"]
mod tests;
