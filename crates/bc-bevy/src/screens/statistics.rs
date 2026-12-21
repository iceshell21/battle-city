//! Statistics overlay formatting: player columns, totals and labels.
//!
//! The left column pads numbers on the left and the right column pads on the
//! right, because the right column is aligned against the screen edge. The
//! asymmetry is deliberate and preserved.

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

#[cfg(test)]
#[path = "../../tests/unit/statistics.rs"]
mod tests;
