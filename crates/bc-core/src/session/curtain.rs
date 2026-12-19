//! Curtain timeline of the stage enter phase.

use crate::constants::frame;
use crate::session::SessionPhase;

/// Time the curtain takes to close, in milliseconds.
pub const CURTAIN_CLOSE: f64 = frame(30);
/// Time at which the stage map is loaded, while fully covered.
pub const MAP_LOAD_AT: f64 = CURTAIN_CLOSE + frame(20);
/// Time at which the curtain starts opening.
pub const CURTAIN_OPEN_AT: f64 = MAP_LOAD_AT + frame(20);
/// End of the enter phase.
pub const ENTER_END: f64 = CURTAIN_OPEN_AT + frame(30);
/// Delay after a won stage before the statistics screen, in milliseconds.
pub const WON_DELAY: f64 = 4000.0;
/// Delay after a lost stage before the statistics screen, in milliseconds.
pub const DEAD_DELAY: f64 = 3000.0;
/// Duration of the rising GAME OVER text, in milliseconds.
pub const GAMEOVER_RISE_DURATION: f64 = 2000.0;
/// End of the game over phase, in milliseconds.
pub const GAMEOVER_END: f64 = GAMEOVER_RISE_DURATION + 3000.0;

/// How much of the screen the curtain covers, from 0 to 1.
///
/// Only the enter phase has a curtain: it closes linearly during the first
/// 30 frames, stays fully closed until the opening starts at frame 70 and
/// opens linearly until frame 100. Every other phase returns 0.
pub fn curtain_progress(phase: SessionPhase, phase_time: f64) -> f64 {
    if phase != SessionPhase::Enter {
        return 0.0;
    }
    if phase_time < CURTAIN_CLOSE {
        phase_time / CURTAIN_CLOSE
    } else if phase_time < CURTAIN_OPEN_AT {
        1.0
    } else {
        let opened = (phase_time - CURTAIN_OPEN_AT) / (ENTER_END - CURTAIN_OPEN_AT);
        1.0 - opened.min(1.0)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/session/curtain.rs"]
mod tests;
