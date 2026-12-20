# Changelog

All notable changes to this project are documented in this file.
The format follows Keep a Changelog, and the project uses semantic versioning.

## [0.2.0] - 2026-12-20

### Added

- Bevy presentation foundation: 256x240 logical screen at 2x, gray frame, black battlefield, ten ordered layers and explicit per-frame rendering.
- Procedural sprite atlas with drawing primitives and the full sprite set: terrain, tanks, bullets, explosions, power-ups, spawn stars, helmets, score popups and the 8x8 pixel font.
- Stage mount and bake: terrain, forest and river layers, eagle placement and swap, river animation, version-based re-bake and stage preview composition.
- Entity sprite synchronization pooled by entity id, with tread animation, helmet blink, and top-left or centered anchors matching the engine coordinates.
- Battle HUD and battlefield overlays: enemy count, lives, autopilot marks, borrow hints, GAME OVER text, stage curtain and press-any-key prompt.
- Input: the core input manager behind the input-state contract, the Bevy keyboard adapter with layout-independent key codes and default two-player bindings, persisted bindings, and the pause toggle with release-all on resume.
- Remote input model for LAN play: guest sample, one-byte codec and host replay.
- Audio: the twelve sound effects embedded in the binary and one shared audio manager implementing the engine audio port.
- Pixel-exact sprite positions snapped to whole logical pixels.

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
