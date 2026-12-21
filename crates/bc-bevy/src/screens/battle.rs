//! Battle screen: owns the running session and drives the battle, statistics
//! and pause overlays.
//!
//! The screen lives in a non-send Bevy resource because [`GameSession`] owns
//! AI controllers that are not `Send`. A route-driven lifecycle mounts it when
//! the battle route is shown, restarts it when the route names another stage
//! and drops it when the route leaves. Each fixed step advances the session and
//! mirrors it into the renderer views; the UI systems then bake the statistics
//! and pause layers.

use bc_core::map::{parse_stage, ParsedStage, StageRegistry};
use bc_core::rng::SeededRng;
use bc_core::session::{GameSession, PlayerConfig, SessionOptions, SessionPhase};
use bc_core::systems::input::PlayerControls;
use bc_core::types::{RawStageConfig, TankColor};
use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::{KeyCode as PhysicalKey, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;

use crate::audio::AudioManager;
use crate::input::{Bindings, Paused, PlayerInput};
use crate::render::hud::{HudView, PauseLayer, StatisticsLayer, HUD_Z, PAUSE_Z, STATISTICS_Z};
use crate::render::stage::{mount_preview, StageView};
use crate::render::ZOOM_LEVEL;
use crate::screens::pause::{
    item_hit, render_pause_menu, render_pause_notice, MenuKey, PauseItem, PauseMenu, PauseMenuView,
};
use crate::screens::route::{Route, RouteHistory};
use crate::screens::statistics::{render_statistics, StatisticsView as StatisticsScreenView};
use crate::store::UiStore;

/// Override of the session RNG seed; `None` draws a fresh time-based seed at
/// every mount so consecutive games differ (the original uses `Math.random`).
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct BattleSeed(pub Option<u32>);

impl BattleSeed {
    /// Seed for one battle.
    fn next(self) -> u32 {
        self.0.unwrap_or_else(clock_seed)
    }
}

/// A seed derived from the wall clock, used only by the presentation adapter.
fn clock_seed() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.subsec_nanos())
        .unwrap_or(0)
}

/// One mounted battle.
pub struct ActiveBattle {
    /// The session being driven.
    pub session: GameSession,
    /// Bindings of the local players, read once at battle start.
    pub controls: Vec<PlayerControls>,
    /// Two-player mode of this battle.
    pub multi: bool,
    /// Mount counter; a restart increments it so the stage remounts.
    pub run: u64,
    /// Stage name last synchronized with the route.
    pub last_synced_stage: String,
    /// Scene identity already mounted in the renderer: run and stage number.
    pub mounted_scene: Option<(u64, u32)>,
    /// Whether the end-of-game handoff already ran.
    pub ended: bool,
    /// Open pause menu, if the battle is paused.
    pub pause_menu: Option<PauseMenu>,
}

/// Non-send storage of the battle screen.
#[derive(Default)]
pub struct BattleSlot {
    /// The mounted battle, if the battle route is shown.
    pub battle: Option<ActiveBattle>,
}

/// Action chosen in the pause menu, applied by the lifecycle system.
#[derive(Resource, Debug, Default)]
pub struct PendingPauseAction(pub Option<PauseItem>);

/// Statistics scene currently shown above the battlefield.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct StatisticsOverlay {
    /// View to draw, `None` hides the overlay.
    pub view: Option<StatisticsScreenView>,
}

/// Baked state of the statistics layer.
#[derive(Resource, Default)]
struct StatisticsRender {
    last: Option<Option<StatisticsScreenView>>,
    image: Option<Handle<Image>>,
}

/// Pause overlay currently shown above the HUD.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct PauseOverlay {
    /// Menu to draw, `None` when not paused.
    pub menu: Option<PauseMenuView>,
    /// Remote-pause notice; always `None` in the battle, kept for the LAN lobby.
    pub notice: Option<String>,
}

/// Baked state of the pause layer.
#[derive(Resource, Default)]
struct PauseRender {
    last: Option<(Option<PauseMenuView>, Option<String>)>,
    image: Option<Handle<Image>>,
}

/// Sequences of the battle screen.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BattleSet {
    /// Mount, restart, unmount and pause actions.
    Lifecycle,
    /// One fixed simulation step.
    Step,
    /// Mirroring the session into the renderer views.
    Sync,
}

/// Bindings of the local players in player order.
pub fn local_controls(multi: bool, bindings: &Bindings) -> Vec<PlayerControls> {
    let count = if multi { 2 } else { 1 };
    bindings.players[..count].to_vec()
}

/// Start-time player configuration: P1 yellow, P2 green in two-player mode.
pub fn player_configs(multi: bool, bindings: &Bindings) -> Vec<PlayerConfig> {
    let mut players = vec![PlayerConfig {
        control: bindings.players[0],
        color: TankColor::Yellow,
        spawn_pos: bc_core::constants::PLAYER1_SPAWN,
    }];
    if multi {
        players.push(PlayerConfig {
            control: bindings.players[1],
            color: TankColor::Green,
            spawn_pos: bc_core::constants::PLAYER2_SPAWN,
        });
    }
    bevy::log::debug!(players = players.len(), "battle players configured");
    players
}

/// Full stage sequence: built-in stages then user stages.
///
/// Invalid user stages are logged and skipped instead of aborting the game.
pub fn stage_sequence(registry: &StageRegistry, custom: &[RawStageConfig]) -> Vec<ParsedStage> {
    registry
        .stages()
        .iter()
        .chain(custom.iter())
        .filter_map(|raw| match parse_stage(raw) {
            Ok(stage) => Some(stage),
            Err(error) => {
                bevy::log::warn!(stage = %raw.name, %error, "stage skipped");
                None
            }
        })
        .collect()
}

/// Index of the starting stage; unknown or missing names start at the first.
pub fn start_stage_index(stages: &[ParsedStage], name: Option<&str>) -> usize {
    name.and_then(|name| stages.iter().position(|stage| stage.name == name))
        .unwrap_or(0)
}

/// Session view of the statistics animation, with live scores and hi-score.
pub fn statistics_view(session: &GameSession, hi_score: u32) -> Option<StatisticsScreenView> {
    let view = session.statistics()?;
    Some(StatisticsScreenView {
        stage_name: view.stage_name.clone(),
        hi_score,
        scores: session.scores(),
        counts: view
            .counts
            .iter()
            .map(|counts| [counts.basic, counts.fast, counts.power, counts.armor])
            .collect(),
        autopilot: view.autopilot.clone(),
        show_total: view.show_total,
    })
}

/// Builds a battle for a stage name.
///
/// The stage name is resolved against the stage sequence; an unknown name
/// falls back to the first stage, and the battle records the resolved name so
/// the caller can canonicalize the route.
fn build_battle(
    stage_name: Option<&str>,
    multi: bool,
    store: &UiStore,
    seed: u32,
    run: u64,
) -> Option<ActiveBattle> {
    let registry = match StageRegistry::builtin() {
        Ok(registry) => registry,
        Err(error) => {
            bevy::log::error!(%error, "built-in stages failed to load");
            return None;
        }
    };
    let stages = stage_sequence(&registry, &store.custom_stages);
    if stages.is_empty() {
        bevy::log::error!("no stage available, battle not mounted");
        return None;
    }
    let index = start_stage_index(&stages, stage_name);
    let session = GameSession::new(
        stages,
        player_configs(multi, &store.bindings),
        index,
        SessionOptions::new(store.autopilot, SeededRng::new(seed)),
    );
    let last_synced_stage = session
        .stage()
        .map(|stage| stage.name.clone())
        .unwrap_or_default();
    bevy::log::info!(
        stage = %last_synced_stage,
        multi,
        seed,
        run,
        "battle session created"
    );
    Some(ActiveBattle {
        session,
        controls: local_controls(multi, &store.bindings),
        multi,
        run,
        last_synced_stage,
        mounted_scene: None,
        ended: false,
        pause_menu: None,
    })
}

/// View and input resources of the battle screen, reset together on every
/// battle transition.
#[derive(SystemParam)]
struct BattleViews<'w> {
    input: ResMut<'w, PlayerInput>,
    paused: ResMut<'w, Paused>,
    stage: ResMut<'w, StageView>,
    hud: ResMut<'w, HudView>,
    statistics: ResMut<'w, StatisticsOverlay>,
    pause: ResMut<'w, PauseOverlay>,
}

impl BattleViews<'_> {
    /// Resets everything a new battle starts from.
    fn reset(&mut self) {
        *self.paused = Paused(false);
        self.input.release_all();
        *self.statistics = StatisticsOverlay::default();
        *self.pause = PauseOverlay::default();
        *self.hud = HudView::default();
    }
}

/// Applies the pending pause action, if any.
fn apply_pending_action(
    slot: &mut BattleSlot,
    pending: &mut PendingPauseAction,
    history: &mut RouteHistory,
    store: &UiStore,
    seed: BattleSeed,
    views: &mut BattleViews,
) {
    let Some(action) = pending.0.take() else {
        return;
    };
    bevy::log::debug!(?action, "pause action");
    match action {
        PauseItem::Resume => {
            *views.paused = Paused(false);
            views.input.release_all();
            views.pause.menu = None;
        }
        PauseItem::RestartStage => {
            let Some(battle) = slot.battle.as_ref() else {
                return;
            };
            let stage_name = battle.last_synced_stage.clone();
            let multi = battle.multi;
            let run = battle.run + 1;
            if let Some(fresh) = build_battle(Some(&stage_name), multi, store, seed.next(), run) {
                slot.battle = Some(fresh);
            }
            *views.paused = Paused(false);
            views.input.release_all();
            views.statistics.view = None;
            views.pause.menu = None;
        }
        PauseItem::StageSelect => {
            if let Some(battle) = slot.battle.as_ref() {
                history.replace(Route::ChooseStage {
                    stage_name: Some(battle.last_synced_stage.clone()),
                    multi: battle.multi,
                });
            }
            *views.paused = Paused(false);
        }
        PauseItem::Title => {
            history.replace(Route::Title);
            *views.paused = Paused(false);
        }
    }
}

/// Mounts, restarts and unmounts the battle with the route.
fn battle_lifecycle(
    mut slot: NonSendMut<BattleSlot>,
    mut pending: ResMut<PendingPauseAction>,
    mut history: ResMut<RouteHistory>,
    store: Res<UiStore>,
    seed: Res<BattleSeed>,
    mut views: BattleViews,
) {
    apply_pending_action(
        &mut slot,
        &mut pending,
        &mut history,
        &store,
        *seed,
        &mut views,
    );

    let route = history.current().cloned().unwrap_or_default();
    match route {
        Route::Battle { stage_name, multi } => {
            let requested = stage_name.as_deref();
            let restart = match slot.battle.as_ref() {
                None => true,
                Some(battle) => {
                    battle.multi != multi || requested != Some(battle.last_synced_stage.as_str())
                }
            };
            if !restart {
                return;
            }
            let run = slot.battle.as_ref().map_or(0, |battle| battle.run + 1);
            match build_battle(requested, multi, &store, seed.next(), run) {
                Some(battle) => {
                    let canonical = battle.last_synced_stage.clone();
                    slot.battle = Some(battle);
                    views.reset();
                    if requested != Some(canonical.as_str()) {
                        bevy::log::debug!(stage = %canonical, "battle route canonicalized");
                        history.replace(Route::Battle {
                            stage_name: Some(canonical),
                            multi,
                        });
                    }
                }
                None => bevy::log::error!("battle mount failed"),
            }
        }
        _ => {
            if slot.battle.take().is_some() {
                views.reset();
                mount_preview(&mut views.stage, &mut views.hud);
                bevy::log::debug!("battle unmounted");
            }
        }
    }
}

/// Opens and closes the pause menu with the pause flag.
fn sync_pause_menu(
    mut slot: NonSendMut<BattleSlot>,
    paused: Res<Paused>,
    mut pause: ResMut<PauseOverlay>,
) {
    let Some(battle) = slot.battle.as_mut() else {
        pause.menu = None;
        return;
    };
    if paused.0 && battle.pause_menu.is_none() {
        battle.pause_menu = Some(PauseMenu::new());
        bevy::log::debug!("pause menu opened");
    } else if !paused.0 {
        battle.pause_menu = None;
    }
    pause.menu = battle
        .pause_menu
        .as_ref()
        .map(|menu| PauseMenuView::new(menu, &battle.controls, 0));
}

/// Keyboard navigation of the pause menu.
fn pause_menu_input(
    keys: Res<ButtonInput<PhysicalKey>>,
    mut slot: NonSendMut<BattleSlot>,
    mut pending: ResMut<PendingPauseAction>,
) {
    let Some(battle) = slot.battle.as_mut() else {
        return;
    };
    let Some(menu) = battle.pause_menu.as_mut() else {
        return;
    };
    let mut pressed: Vec<PhysicalKey> = keys.get_just_pressed().copied().collect();
    pressed.sort();
    for physical in pressed {
        let Some(key) = crate::screens::pause::menu_key(physical, &battle.controls) else {
            continue;
        };
        match key {
            MenuKey::Up => menu.move_up(),
            MenuKey::Down => menu.move_down(),
            MenuKey::Confirm => pending.0 = Some(menu.selected()),
            MenuKey::Left | MenuKey::Right | MenuKey::Back => {}
        }
        bevy::log::debug!(?key, index = menu.index(), "pause menu key");
        break;
    }
}

/// Mouse hover and click of the pause menu.
fn pause_menu_mouse(
    mut cursor: MessageReader<CursorMoved>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut last: Local<Option<Vec2>>,
    mut slot: NonSendMut<BattleSlot>,
    mut pending: ResMut<PendingPauseAction>,
) {
    let Some(battle) = slot.battle.as_mut() else {
        return;
    };
    let Some(menu) = battle.pause_menu.as_mut() else {
        return;
    };
    for event in cursor.read() {
        *last = Some(event.position / ZOOM_LEVEL);
    }
    let Some(position) = *last else {
        return;
    };
    let point = (position.x.round() as i32, position.y.round() as i32);
    let hit = PauseItem::ALL.iter().enumerate().find_map(|(index, item)| {
        let (x, y, width, height) = item_hit(index, item.label());
        ((x..x + width).contains(&point.0) && (y..y + height).contains(&point.1)).then_some(index)
    });
    if let Some(index) = hit {
        menu.hover(index);
        if mouse.just_pressed(MouseButton::Left) {
            pending.0 = Some(PauseItem::ALL[index]);
        }
    }
}

/// Escape toggles pause of the running battle, before it has ended.
fn toggle_battle_pause(
    mut keys: MessageReader<KeyboardInput>,
    slot: NonSend<BattleSlot>,
    mut paused: ResMut<Paused>,
    mut input: ResMut<PlayerInput>,
    mut audio: ResMut<AudioManager>,
) {
    let Some(battle) = slot.battle.as_ref() else {
        return;
    };
    if battle.session.phase() == SessionPhase::Ended {
        return;
    }
    for key in keys.read() {
        if key.key_code != PhysicalKey::Escape || key.state != ButtonState::Pressed || key.repeat {
            continue;
        }
        paused.0 = !paused.0;
        audio.request(bc_core::types::SoundName::Pause);
        if !paused.0 {
            input.release_all();
        }
        bevy::log::debug!(paused = paused.0, "battle pause toggled");
    }
}

/// Advances the session by one fixed step.
fn step_battle(
    time: Res<Time<Fixed>>,
    input: Res<PlayerInput>,
    paused: Res<Paused>,
    mut audio: ResMut<AudioManager>,
    mut slot: NonSendMut<BattleSlot>,
) {
    let Some(battle) = slot.battle.as_mut() else {
        return;
    };
    if paused.0 {
        return;
    }
    let delta = time.delta_secs_f64() * 1000.0;
    battle.session.step(delta, input.manager(), &mut *audio);
}

/// Mirrors the session scene into the stage and HUD views.
fn sync_battle_scene(
    mut slot: NonSendMut<BattleSlot>,
    mut stage: ResMut<StageView>,
    mut hud: ResMut<HudView>,
) {
    let Some(battle) = slot.battle.as_mut() else {
        return;
    };
    let identity = battle
        .session
        .scene
        .as_ref()
        .map(|scene| (battle.run, scene.stage_number));
    if identity.is_some() && battle.mounted_scene != identity {
        if let Some(scene) = battle.session.scene.as_ref() {
            stage.set_stage(scene.world.terrain.clone());
            bevy::log::debug!(
                stage = %battle.last_synced_stage,
                tanks = scene.world.tanks.len(),
                "battle scene mounted"
            );
        }
        battle.mounted_scene = identity;
    }
    if let Some(scene) = battle.session.scene.as_ref() {
        if let Some(snapshot) = stage.snapshot.as_mut() {
            snapshot.map = scene.world.terrain.clone();
            snapshot.time = scene.time;
            snapshot.tanks = scene.world.tanks.clone();
            snapshot.bullets = scene.world.bullets.clone();
            snapshot.explosions = scene.world.explosions.clone();
            snapshot.power_ups = scene.world.power_ups.clone();
            snapshot.score_popups = scene.world.score_popups.clone();
            snapshot.flickers = scene_flickers(scene);
        }
    }
    let next = HudView::from_session(&battle.session);
    if *hud != next {
        *hud = next;
    }
}

/// Spawn flickers of a scene: player spawns first, then bot spawns.
fn scene_flickers(scene: &bc_core::scene::BattleScene) -> Vec<bc_core::entities::Flicker> {
    let mut flickers = Vec::new();
    for slot in &scene.player_slots {
        if let Some(flicker) = &slot.flicker {
            flickers.push(flicker.clone());
        }
    }
    flickers.extend(scene.bot_flickers.iter().cloned());
    flickers
}

/// Synchronizes stage progression, the statistics view and the final handoff.
fn sync_battle_flow(
    mut slot: NonSendMut<BattleSlot>,
    mut history: ResMut<RouteHistory>,
    mut store: ResMut<UiStore>,
    mut statistics: ResMut<StatisticsOverlay>,
) {
    let Some(battle) = slot.battle.as_mut() else {
        return;
    };
    let current = battle
        .session
        .stage()
        .map(|stage| stage.name.clone())
        .unwrap_or_default();
    if current != battle.last_synced_stage {
        battle.last_synced_stage = current.clone();
        bevy::log::debug!(stage = %current, "session advanced to the next stage");
        history.replace(Route::Battle {
            stage_name: Some(current.clone()),
            multi: battle.multi,
        });
    }

    let next_statistics = statistics_view(&battle.session, store.hi_score);
    if statistics.view != next_statistics {
        statistics.view = next_statistics;
    }

    if battle.session.phase() != SessionPhase::Ended || battle.ended {
        return;
    }
    battle.ended = true;
    let result = crate::store::GameResult {
        stage_name: current,
        scores: battle.session.scores(),
        cleared: battle.session.cleared,
        autopilot: battle
            .session
            .stage_end_autopilot
            .clone()
            .unwrap_or_else(|| vec![false; battle.session.players.len()]),
    };
    bevy::log::info!(
        stage = %result.stage_name,
        cleared = result.cleared,
        "battle finished"
    );
    store.finish_game(result);
    history.replace(Route::GameOver {
        multi: battle.multi,
    });
}

/// Bakes the statistics layer when its view changes.
fn sync_statistics_overlay(
    mut commands: Commands,
    overlay: Res<StatisticsOverlay>,
    atlas: Res<crate::render::atlas::SharedAtlas>,
    mut images: ResMut<Assets<Image>>,
    mut render: ResMut<StatisticsRender>,
    layer: Query<Entity, With<StatisticsLayer>>,
) {
    let Ok(entity) = layer.single() else {
        return;
    };
    if render.last.as_ref() == Some(&overlay.view) {
        return;
    }
    render.last = Some(overlay.view.clone());
    match &overlay.view {
        Some(view) => match render_statistics(view, &atlas.0) {
            Ok(canvas) => {
                let handle = images.add(crate::render::atlas::image_from_canvas(&canvas));
                if let Some(old) = render.image.replace(handle.clone()) {
                    images.remove(&old);
                }
                commands
                    .entity(entity)
                    .insert((Sprite::from_image(handle), Visibility::Visible));
                bevy::log::debug!("statistics overlay mounted");
            }
            Err(error) => {
                bevy::log::error!(%error, "statistics overlay failed to render");
                commands.entity(entity).insert(Visibility::Hidden);
            }
        },
        None => {
            if let Some(old) = render.image.take() {
                images.remove(&old);
            }
            commands.entity(entity).insert(Visibility::Hidden);
            bevy::log::debug!("statistics overlay unmounted");
        }
    }
}

/// Bakes the pause layer when its view changes.
fn sync_pause_overlay(
    mut commands: Commands,
    overlay: Res<PauseOverlay>,
    mut images: ResMut<Assets<Image>>,
    mut render: ResMut<PauseRender>,
    layer: Query<Entity, With<PauseLayer>>,
) {
    let Ok(entity) = layer.single() else {
        return;
    };
    let key = (overlay.menu.clone(), overlay.notice.clone());
    if render.last.as_ref() == Some(&key) {
        return;
    }
    render.last = Some(key);
    let canvas = match (&overlay.menu, &overlay.notice) {
        (None, None) => {
            if let Some(old) = render.image.take() {
                images.remove(&old);
            }
            commands.entity(entity).insert(Visibility::Hidden);
            return;
        }
        (Some(menu), _) => render_pause_menu(menu),
        (None, Some(notice)) => render_pause_notice(notice),
    };
    let handle = images.add(crate::render::atlas::image_from_canvas(&canvas));
    if let Some(old) = render.image.replace(handle.clone()) {
        images.remove(&old);
    }
    commands
        .entity(entity)
        .insert((Sprite::from_image(handle), Visibility::Visible));
    bevy::log::debug!("pause overlay baked");
}

/// Battle screen plugin.
#[derive(Debug, Clone, Copy, Default)]
pub struct BattlePlugin;

impl Plugin for BattlePlugin {
    fn build(&self, app: &mut App) {
        app.world_mut().insert_non_send(BattleSlot::default());
        app.init_resource::<BattleSeed>()
            .init_resource::<PendingPauseAction>()
            .init_resource::<StatisticsOverlay>()
            .init_resource::<StatisticsRender>()
            .init_resource::<PauseOverlay>()
            .init_resource::<PauseRender>()
            .configure_sets(
                FixedUpdate,
                (BattleSet::Step, BattleSet::Sync)
                    .chain()
                    .before(crate::input::end_input_tick),
            )
            .add_systems(PreUpdate, toggle_battle_pause)
            .add_systems(
                Update,
                (
                    sync_pause_menu,
                    pause_menu_input,
                    pause_menu_mouse,
                    battle_lifecycle,
                    sync_statistics_overlay,
                    sync_pause_overlay,
                )
                    .chain()
                    .in_set(BattleSet::Lifecycle)
                    .before(crate::render::RenderSet::Mount),
            )
            .add_systems(
                FixedUpdate,
                (
                    step_battle.in_set(BattleSet::Step),
                    sync_battle_scene.in_set(BattleSet::Sync),
                    sync_battle_flow.in_set(BattleSet::Sync),
                )
                    .chain()
                    .before(crate::input::end_input_tick),
            );
    }
}

/// Z order of the battle overlay layers, bottom to top.
pub fn overlay_z_order() -> [f32; 3] {
    [STATISTICS_Z, HUD_Z, PAUSE_Z]
}

#[cfg(test)]
#[path = "../../tests/unit/battle.rs"]
mod tests;
