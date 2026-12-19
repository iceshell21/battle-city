//! Statistics screen animation model.
//!
//! The screen reveals the per-player kill counts row by row after a stage,
//! then shows the total. The session drives it with a fixed-step delta and a
//! callback that plays one sound per revealed frame.

use std::collections::VecDeque;

use crate::types::TankLevel;

/// Per-level kill counts in the fixed basic, fast, power, armor order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelCounts {
    /// Kills of basic tanks.
    pub basic: i32,
    /// Kills of fast tanks.
    pub fast: i32,
    /// Kills of power tanks.
    pub power: i32,
    /// Kills of armor tanks.
    pub armor: i32,
}

impl LevelCounts {
    /// Reads the count of one level.
    pub fn get(&self, level: TankLevel) -> i32 {
        match level {
            TankLevel::Basic => self.basic,
            TankLevel::Fast => self.fast,
            TankLevel::Power => self.power,
            TankLevel::Armor => self.armor,
        }
    }

    /// Writes the count of one level.
    pub fn set(&mut self, level: TankLevel, value: i32) {
        match level {
            TankLevel::Basic => self.basic = value,
            TankLevel::Fast => self.fast = value,
            TankLevel::Power => self.power = value,
            TankLevel::Armor => self.armor = value,
        }
    }
}

/// Creates a record with the same value in every level.
pub fn empty_counts(value: i32) -> LevelCounts {
    LevelCounts {
        basic: value,
        fast: value,
        power: value,
        armor: value,
    }
}

/// Public view of the statistics screen.
#[derive(Debug, Clone, PartialEq)]
pub struct StatisticsView {
    /// Name of the finished stage.
    pub stage_name: String,
    /// Per-player counts; -1 means the row was not played yet.
    pub counts: Vec<LevelCounts>,
    /// Whether the total row is shown.
    pub show_total: bool,
    /// Per-player autopilot flag captured when the stage result was decided.
    pub autopilot: Vec<bool>,
}

/// One scheduled reveal of the animation.
#[derive(Debug, Clone, PartialEq)]
struct StatisticsFrame {
    /// Elapsed time at which the frame is applied.
    at: f64,
    /// Level to write, or `None` for the total row.
    level: Option<TankLevel>,
    /// Per-player values written for a level frame.
    values: Vec<i32>,
}

/// Milliseconds the total row stays after the last frame.
pub const TOTAL_HOLD: f64 = 1000.0;

/// Row-by-row reveal animation of the stage statistics.
#[derive(Debug, Clone)]
pub struct StatisticsAnimation {
    view: StatisticsView,
    frames: VecDeque<StatisticsFrame>,
    end: f64,
    elapsed: f64,
}

impl StatisticsAnimation {
    /// Builds the view and the frame schedule from the stage kill table.
    ///
    /// `kill_info` holds one record per player; `autopilot` is the captured
    /// per-player CPU flag.
    pub fn new(stage_name: String, kill_info: &[LevelCounts], autopilot: Vec<bool>) -> Self {
        tracing::trace!(
            players = kill_info.len(),
            stage = %stage_name,
            "statistics animation constructed"
        );
        let view = StatisticsView {
            stage_name,
            counts: kill_info.iter().map(|_| empty_counts(-1)).collect(),
            show_total: false,
            autopilot,
        };

        let mut frames = VecDeque::new();
        let mut t = 500.0;
        for level in TankLevel::ALL {
            t += 250.0;
            match kill_info.iter().map(|counts| counts.get(level)).max() {
                None => {}
                Some(0) => frames.push_back(StatisticsFrame {
                    at: t,
                    level: Some(level),
                    values: kill_info.iter().map(|_| 0).collect(),
                }),
                Some(kill_count) => {
                    for n in 1..=kill_count {
                        frames.push_back(StatisticsFrame {
                            at: t,
                            level: Some(level),
                            values: kill_info
                                .iter()
                                .map(|counts| n.min(counts.get(level)))
                                .collect(),
                        });
                        t += 160.0;
                    }
                }
            }
            t += 200.0;
        }
        t += 200.0;
        frames.push_back(StatisticsFrame {
            at: t,
            level: None,
            values: Vec::new(),
        });
        let end = t + TOTAL_HOLD;
        tracing::debug!(
            frames = frames.len(),
            end,
            "statistics frame schedule built"
        );

        Self {
            view,
            frames,
            end,
            elapsed: 0.0,
        }
    }

    /// Current view of the screen.
    pub fn view(&self) -> &StatisticsView {
        &self.view
    }

    /// Whether the animation has played past its final hold.
    pub fn done(&self) -> bool {
        self.elapsed >= self.end
    }

    /// Advances the animation, calling `on_tick` once per consumed frame.
    ///
    /// A frame is consumed when its scheduled time is at or before the
    /// elapsed time, so one large delta can reveal several frames.
    pub fn advance(&mut self, delta: f64, mut on_tick: impl FnMut()) {
        self.elapsed += delta;
        while let Some(frame) = self.frames.front() {
            if frame.at > self.elapsed {
                break;
            }
            let Some(frame) = self.frames.pop_front() else {
                break;
            };
            on_tick();
            match frame.level {
                None => self.view.show_total = true,
                Some(level) => {
                    for (index, value) in frame.values.into_iter().enumerate() {
                        if let Some(counts) = self.view.counts.get_mut(index) {
                            counts.set(level, value);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/statistics.rs"]
mod tests;
