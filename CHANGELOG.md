# Changelog

All notable changes to this project are documented in this file.
The format follows Keep a Changelog, and the project uses semantic versioning.

## [Unreleased]

## [0.1.0] - 2026-12-19

### Added

- Deterministic game core with a fixed-timestep loop, seeded RNG and explicit delta time.
- Tank, bullet, explosion, power-up and score-popup entities with their systems.
- Terrain map with brick, steel, river, snow and forest layers, the eagle and shovel conversion.
- Battle scene: spawning, driving, collisions, scoring, kills, power-up effects, stage outcome and cleanup.
- AI helpers: spot grid, environment perception, firing lanes, dig and BFS pathfinding, fire estimates, bot brain, teammate brain, defense routes, eagle threat and self-defense.
- Session layer with stage loading, phases, statistics animation and the stage-enter curtain.
- Stage data: RON schema for the 35 built-in stages and the stage registry.
- Headless arena runner with a CLI, invariants and JSON/JUnit reports.
