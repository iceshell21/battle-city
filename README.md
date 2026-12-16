# Battle City

> A native Battle City tank game in Rust, with a deterministic core and a Bevy presentation layer.

The project is a Rust workspace split into a pure game core, a thin presentation
shell and a headless scenario runner. The simulation advances at a fixed 60 Hz
step and is driven by explicit input, time and a seeded RNG, so runs are
reproducible outside the window.

The game is at its foundation stage: the deterministic core, the workspace and
the headless runner exist; the presentation binary is a placeholder until the
rendering milestone.

## Quick Start

```bash
cargo build --workspace
cargo run -p bc-arena -- --scenario smoke --runs 1 --seed 7
cargo test --workspace
```

## Key Features

- **Deterministic core** - fixed 1/60 s step, seeded mulberry32 RNG, no engine dependency.
- **Thin Bevy layer** - window, input, rendering and audio only; game rules stay in the core.
- **Headless arena** - scenario runs with machine-readable reports for batch checks.
- **Structural checks** - `xtask check-status` validates the repository surface.

## Example

```bash
$ cargo run -p bc-arena -- --scenario smoke --runs 2 --seed 7
{"run":0,"seed":7,"ticks":599,"fingerprint":"0xddae81c72264360d","passed":true,"violations":[]}
{"run":1,"seed":8,"ticks":599,"fingerprint":"0xb03a8a6040d2e914","passed":true,"violations":[]}
```

## Architecture

| Crate | Role | Depends on |
|-------|------|------------|
| `bc-core` | Deterministic game rules, state, RNG, loop | - |
| `bc-bevy` | Bevy presentation: window, input, render, audio, HUD | `bc-core` |
| `bc-arena` | Headless scenario runner and reports | `bc-core` |
| `xtask` | Repository checks and maintenance commands | - |

Dependency rules:

- `bc-core` never depends on an engine or on another workspace crate.
- `bc-bevy` and `bc-arena` depend on `bc-core`, never on each other.
- The presentation layer holds no game rules: a decision that changes game
  state belongs to `bc-core`.

Determinism:

- Fixed logic step of `1/60` s (`bc_core::FIXED_DT`); the loop never reads a clock.
- One seeded RNG stream (`SeededRng`, mulberry32).
- Simulation math uses `f64`, matching IEEE-754 double behavior.

## Command-Line Tools

`bc-arena`:

```bash
cargo run -p bc-arena -- --scenario <name|path> --runs <N> --seed <S> --output <json|junit>
```

| Option | Default | Meaning |
|--------|---------|---------|
| `--scenario` | `smoke` | Scenario name or path |
| `--runs` | `1` | Number of runs; run `n` uses seed `S + n` |
| `--seed` | `0` | Base seed of the RNG |
| `--output` | `json` | One JSON object per run, or a JUnit XML suite |

Exit codes: `0` all runs passed, `1` invariant violated, `2` run crashed,
`3` configuration error.

`xtask`:

```bash
cargo run -p xtask -- check-status
```

Validates tracked-file extensions, the status table schema, commit footers,
the `.rs` comment policy, test naming and the `.gitignore` allowlist.

## Documentation

| Guide | Description |
|-------|-------------|
| [Project Status](docs/STATUS.md) | Task-level implementation status |
