//! Fixed-step accumulator loop with injected time.
//!
//! The loop converts variable real-time deltas into whole logic steps. It
//! holds no clock: the caller passes the current time to every call, which
//! keeps it deterministic and testable.

/// Largest real-time delta fed into the accumulator, in milliseconds.
pub const MAX_FRAME_DELTA_MS: f64 = 250.0;

/// Fixed-step loop state.
#[derive(Debug)]
pub struct FixedStepLoop {
    step_ms: f64,
    accumulator_ms: f64,
    last_time_ms: f64,
    running: bool,
    paused: bool,
}

impl FixedStepLoop {
    /// Creates a loop with the given logic step in milliseconds.
    pub fn new(step_ms: f64) -> Self {
        tracing::debug!(step_ms, "creating fixed-step loop");
        Self {
            step_ms,
            accumulator_ms: 0.0,
            last_time_ms: 0.0,
            running: false,
            paused: false,
        }
    }

    /// Starts the loop at `now_ms`; does nothing if it is already running.
    pub fn start(&mut self, now_ms: f64) {
        if self.running {
            tracing::trace!("start ignored, loop already running");
            return;
        }
        self.running = true;
        self.last_time_ms = now_ms;
        tracing::debug!(now_ms, "loop started");
    }

    /// Stops the loop; a later [`Self::advance`] cannot produce steps.
    pub fn stop(&mut self) {
        if !self.running {
            return;
        }
        self.running = false;
        tracing::debug!("loop stopped");
    }

    /// Whether the loop is running.
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Pauses or resumes the loop.
    ///
    /// Resuming resets the time base and the accumulator so no time is
    /// replayed, and returns `true` so the caller can suppress held input.
    /// Returns `false` when the state did not actually change.
    pub fn set_paused(&mut self, paused: bool, now_ms: f64) -> bool {
        if paused {
            if self.paused {
                return false;
            }
            self.paused = true;
            tracing::debug!(accumulator_ms = self.accumulator_ms, "loop paused");
            return false;
        }
        if !self.paused {
            return false;
        }
        self.paused = false;
        self.last_time_ms = now_ms;
        self.accumulator_ms = 0.0;
        tracing::debug!("loop resumed, accumulator reset");
        true
    }

    /// Whether the loop is paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Advances time to `now_ms` and returns how many logic steps to run.
    ///
    /// The caller runs one simulation step per returned unit. Time keeps
    /// flowing while paused for the clock, but no steps are produced and the
    /// accumulator is kept until a resume resets it. A backwards clock
    /// decreases the accumulator, matching the reference loop.
    pub fn advance(&mut self, now_ms: f64) -> u32 {
        if !self.running {
            return 0;
        }
        let mut delta = now_ms - self.last_time_ms;
        self.last_time_ms = now_ms;
        if delta > MAX_FRAME_DELTA_MS {
            tracing::debug!(delta, "clamping frame delta");
            delta = MAX_FRAME_DELTA_MS;
        }
        if self.paused {
            return 0;
        }
        self.accumulator_ms += delta;
        let steps = (self.accumulator_ms / self.step_ms) as u32;
        self.accumulator_ms -= f64::from(steps) * self.step_ms;
        if steps > 0 {
            tracing::trace!(steps, accumulator_ms = self.accumulator_ms, "loop advanced");
        }
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_advances_multiple_steps_for_large_delta() {
        let mut game_loop = FixedStepLoop::new(10.0);
        game_loop.start(0.0);
        assert_eq!(game_loop.advance(25.0), 2);
        assert_eq!(game_loop.advance(30.0), 1);
    }

    #[test]
    fn test_clamps_huge_delta() {
        let mut game_loop = FixedStepLoop::new(10.0);
        game_loop.start(0.0);
        assert_eq!(game_loop.advance(10_000.0), 25);
    }

    #[test]
    fn test_pause_keeps_accumulator_without_steps() {
        let mut game_loop = FixedStepLoop::new(10.0);
        game_loop.start(0.0);
        assert_eq!(game_loop.advance(5.0), 0);
        assert!(!game_loop.set_paused(true, 5.0));
        assert_eq!(game_loop.advance(500.0), 0);
        assert!(game_loop.is_paused());
    }

    #[test]
    fn test_resume_resets_accumulator() {
        let mut game_loop = FixedStepLoop::new(10.0);
        game_loop.start(0.0);
        assert_eq!(game_loop.advance(5.0), 0);
        game_loop.set_paused(true, 5.0);
        game_loop.advance(500.0);
        assert!(game_loop.set_paused(false, 500.0));
        assert_eq!(game_loop.advance(505.0), 0);
        assert_eq!(game_loop.advance(510.0), 1);
    }

    #[test]
    fn test_resume_without_pause_returns_false() {
        let mut game_loop = FixedStepLoop::new(10.0);
        game_loop.start(0.0);
        assert!(!game_loop.set_paused(false, 0.0));
    }

    #[test]
    fn test_start_is_idempotent() {
        let mut game_loop = FixedStepLoop::new(10.0);
        game_loop.start(0.0);
        assert_eq!(game_loop.advance(10.0), 1);
        game_loop.start(100.0);
        assert_eq!(game_loop.advance(110.0), 10);
    }

    #[test]
    fn test_stop_blocks_advance() {
        let mut game_loop = FixedStepLoop::new(10.0);
        game_loop.start(0.0);
        game_loop.stop();
        assert!(!game_loop.is_running());
        assert_eq!(game_loop.advance(100.0), 0);
    }

    #[test]
    fn test_advance_without_start_does_nothing() {
        let mut game_loop = FixedStepLoop::new(10.0);
        assert_eq!(game_loop.advance(100.0), 0);
    }
}
