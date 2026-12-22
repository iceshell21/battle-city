//! Deterministic game core of Battle City.
//!
//! This crate owns all game rules and does not depend on any engine or
//! presentation crate. The simulation advances in fixed steps of [`FIXED_DT`]
//! seconds and is fully driven by explicit input, time and a seeded RNG.

pub mod ai;
pub mod constants;
pub mod demo;
pub mod entities;
pub mod game_loop;
pub mod map;
pub mod physics;
pub mod rng;
pub mod scene;
pub mod session;
pub mod statistics;
pub mod systems;
pub mod types;
pub mod values;
pub mod world;

/// Fixed timestep of the simulation in seconds (60 Hz).
pub const FIXED_DT: f64 = 1.0 / 60.0;
