# Changelog

All notable changes to this project are documented in this file.
The format follows Keep a Changelog, and the project uses semantic versioning.

## [0.5.0] - 2026-12-30

### Added

- Build-time version and build timestamp constants: the Bevy build script injects `BC_BUILD_TIME` as a local timestamp in `YYYY/M/D HH:MM:SS` form (with an explicit `BC_BUILD_TIME` environment override), and the about dialog shows the crate version and injected build timestamp.
- Application entry wiring: the title screen is the default startup route with its topmost title layer, canvas bake on route entry, state reset and hiding off-title, keyboard and pointer menu input, about and help overlays with input consumption, the options shortcut binding rule and preserved `BC_ROUTE` deep links.
- Title LAN entry: a one-shot background TCP probe of the configured relay address enables the `lan battle` row only when the relay is reachable, preserving the current selection; `BC_RELAY_HOST=1` starts the in-process relay before the probe.

## [0.4.0] - 2026-12-29

### Added

- `bc-lan` crate: wire protocol and TCP framing with endpoint constants and transport limits, room registry with a 32-room cap, monotonic room IDs, host and guest seats, snapshot notifications and host/guest leave semantics, plus LAN address discovery and info probe mapping.
- LAN relay service: connection handshake, control-versus-relay classification, opaque peer forwarding under the blind peer trust model, abrupt idempotent shutdown and in-process host startup behind `BC_RELAY_HOST`.
- LAN client session: connect/disconnect lifecycle, outbound send guard, inbound routing, partner notices, room-closed handling, lobby actions, start-game guard, finish-game reporting and no reconnection or room resume.
- Frame protocol: scene frames with packed terrain bitmaps, rounded entity tuples, full-map plus brick/steel deltas, mirror reconstruction with id gating, optional view and statistics payloads, and the sound cap.
- Input relay: one-byte input sample codec, guest sampling loop, synthetic remote keys, host tick counter and remote input reconciliation.
- Pause ownership: host pause pipeline, guest pause requests and notifications, auto-pause on background focus loss and per-role pause UI.
- Lobby UI and adapter: connection, room list, create and room pages with keyboard and focus handling, room rows, stage previews, result line and render priority.
- Battle runtime: host setup with fixed-step broadcast cadence and end-of-game handling, guest fixed-step input loop and mirrored render loop with no prediction or lockstep.
- Bevy LAN runtime wiring: `LanRuntime` state and route lifecycle, LAN transport pump, lobby overlay baking, host/guest battle schedule integration, score recording and view reset, and the `BattleSet` feed/bake/step ordering.
- LAN lobby is reachable through the `BC_ROUTE=#/lobby` deep link; title and menu entry wiring is added in M5.

## [0.3.0] - 2026-12-22

### Added

- UI shell: in-process route model with history and canonical redirects, the versioned UI store envelope, and the current-screen dispatch state.
- Screen models and renderers: title, choose stage, options, game over, statistics, battle, editor, gallery and stage list; about and help overlays; the shared overlay frame.
- Battle view: the session driver in a non-send Bevy resource, the battle view snapshot, stage mirroring, stage progression, the end-of-game handoff, statistics mounting, the pause menu with keyboard and mouse, and `BC_ROUTE` deep links.
- Pixel UI kit: monospaced text with wrapping, the logical pointer, area and text buttons, focus frame, half-size hint, controlled text input, blink clock, popup modal, canvas cache and terrain palette icons.
- Editor: stage model with lossy raw conversion, focus state machine, painting gestures, save validation, map and config views, hex adjuster and help.
- Gallery with animated statistics, tanks, texts, misc, title-scene, gameover and info tabs, plus the deterministic fire demo and its two-lane view.
- Stage list: paginated card grid, focus handling, play/edit/delete actions, RON import/export validation and help.
- Menu-key vocabulary shared by every menu screen.

### Fixed

- The render root now sits inside the camera view, so the window shows the game instead of a black screen.
- The logical screen scales with the window instead of staying at a fixed 2x.
- Tanks face their movement direction, overlay textures live until the sprite switch, and the statistics scene paints its opaque black backdrop.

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
