//! Headless scenario runner for the deterministic game core.

mod cli;
mod report;

use std::process::ExitCode;

use bc_core::{game_loop::FixedStepLoop, rng::SeededRng};

use crate::cli::{Args, OutputFormat};
use crate::report::RunReport;

/// Number of fixed steps executed by the smoke scenario.
const SMOKE_TICKS: u32 = 600;
/// FNV-1a offset basis.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a prime.
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn main() -> ExitCode {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("config error: {error}");
            return ExitCode::from(3);
        }
    };
    if args.scenario != "smoke" {
        eprintln!("config error: unknown scenario {:?}", args.scenario);
        return ExitCode::from(3);
    }
    match std::panic::catch_unwind(|| run_all(&args)) {
        Ok(reports) => {
            match args.output {
                OutputFormat::Json => {
                    for report in &reports {
                        println!("{}", report.to_json());
                    }
                }
                OutputFormat::Junit => print!("{}", report::junit_suite(&args.scenario, &reports)),
            }
            if reports.iter().all(RunReport::passed) {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
                .unwrap_or("unknown panic");
            eprintln!("run crashed: {message}");
            ExitCode::from(2)
        }
    }
}

fn run_all(args: &Args) -> Vec<RunReport> {
    (0..args.runs)
        .map(|run| run_smoke(args.seed.wrapping_add(run), run))
        .collect()
}

fn run_smoke(seed: u32, run: u32) -> RunReport {
    let mut violations = Vec::new();
    let mut rng = SeededRng::new(seed);
    let step_ms = bc_core::FIXED_DT * 1000.0;
    let mut game_loop = FixedStepLoop::new(step_ms);
    game_loop.start(0.0);

    let mut fingerprint = FNV_OFFSET;
    let mut ticks = 0u32;
    for tick in 1..=SMOKE_TICKS {
        let steps = game_loop.advance(f64::from(tick) * step_ms);
        if steps > 2 {
            violations.push(format!("tick {tick}: {steps} steps in one advance"));
        }
        for _ in 0..steps {
            let value = rng.next_f64();
            if !value.is_finite() {
                violations.push(format!("tick {tick}: non-finite rng value"));
            }
            for byte in value.to_bits().to_le_bytes() {
                fingerprint ^= u64::from(byte);
                fingerprint = fingerprint.wrapping_mul(FNV_PRIME);
            }
            ticks += 1;
        }
    }
    if !(SMOKE_TICKS - 1..=SMOKE_TICKS).contains(&ticks) {
        violations.push(format!(
            "expected {SMOKE_TICKS} ticks (one may shift due to f64 time), got {ticks}"
        ));
    }
    tracing::info!(run, seed, ticks, "smoke run finished");
    RunReport {
        run,
        seed,
        ticks,
        fingerprint,
        violations,
    }
}
