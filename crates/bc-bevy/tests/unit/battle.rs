use std::time::Duration;

use super::*;
use bc_core::map::TerrainMap;
use bc_core::session::Pilot;
use bc_core::statistics::{empty_counts, StatisticsAnimation};
use bevy::audio::{AudioPlayer, AudioSource};
use bevy::input::keyboard::{Key, NativeKey};
use bevy::time::TimeUpdateStrategy;
use bevy::transform::TransformPlugin;

use crate::audio::SoundPlugin;
use crate::input::InputPlugin;
use crate::render::RenderPlugin;
use crate::store::StorePlugin;

fn stage(name: &str) -> ParsedStage {
    ParsedStage {
        name: String::from(name),
        difficulty: 1,
        terrain: TerrainMap::new(),
        bots: Vec::new(),
    }
}

fn session() -> GameSession {
    GameSession::new(
        vec![stage("Stage 1")],
        player_configs(false, &Bindings::default()),
        0,
        SessionOptions::new(false, SeededRng::new(1)),
    )
}

fn battle_route(name: &str, multi: bool) -> Route {
    Route::Battle {
        stage_name: Some(String::from(name)),
        multi,
    }
}

#[derive(Default)]
struct SilentAudio;

impl bc_core::types::AudioPort for SilentAudio {
    fn play(&mut self, _name: bc_core::types::SoundName) {}
}

fn key_event(key: PhysicalKey, state: ButtonState) -> KeyboardInput {
    KeyboardInput {
        key_code: key,
        logical_key: Key::Unidentified(NativeKey::Unidentified),
        state,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    }
}

fn test_app(route: Route) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin));
    app.insert_resource(Assets::<Image>::default());
    app.insert_resource(Time::<Fixed>::from_hz(60.0));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));
    app.insert_resource(BattleSeed(Some(1)));
    app.insert_resource(RouteHistory::new(route));
    app.insert_resource(ButtonInput::<PhysicalKey>::default());
    app.insert_resource(ButtonInput::<MouseButton>::default());
    app.add_message::<CursorMoved>();
    app.add_plugins((
        RenderPlugin,
        InputPlugin,
        SoundPlugin,
        StorePlugin,
        BattlePlugin,
    ));
    app.update();
    app
}

fn current_route(app: &App) -> Route {
    app.world()
        .resource::<RouteHistory>()
        .current()
        .cloned()
        .expect("a route")
}

fn escape(app: &mut App) {
    app.world_mut()
        .write_message(key_event(PhysicalKey::Escape, ButtonState::Pressed));
}

#[test]
fn test_view_snapshot_maps_session() {
    let mut session = session();
    let view = HudView::from_session(&session);
    assert!(!view.hud_visible);
    assert_eq!(view.remaining_bots, 0);
    assert!(view.lives.is_empty());
    assert!(view.can_borrow_life.is_empty());
    assert_eq!(view.autopilot, vec![false]);
    assert_eq!(view.stage_name, "Stage 1");
    assert_eq!(view.gameover_progress, None);
    assert_eq!(view.curtain, 0.0);

    let mut audio = SilentAudio;
    let input = bc_core::systems::input::InputManager::default();
    session.step(250.0, &input, &mut audio);
    assert_eq!(HudView::from_session(&session).curtain, session.curtain());

    session.load_stage();
    session.enter_phase(SessionPhase::Playing);
    let view = HudView::from_session(&session);
    assert!(view.hud_visible);
    assert_eq!(
        view.lives,
        session.scene.as_ref().unwrap().lives(&session.players)
    );
    assert_eq!(view.can_borrow_life, vec![false]);
    session.players[0].pilot = Pilot::Autopilot;
    assert_eq!(HudView::from_session(&session).autopilot, vec![true]);

    session.enter_phase(SessionPhase::Gameover);
    session.step(1000.0, &input, &mut audio);
    let view = HudView::from_session(&session);
    assert_eq!(view.gameover_progress, Some(session.gameover_progress()));
}

#[test]
fn test_player_configs_single_and_multi() {
    let bindings = Bindings::default();
    let single = player_configs(false, &bindings);
    assert_eq!(single.len(), 1);
    assert_eq!(single[0].color, TankColor::Yellow);
    assert_eq!(single[0].spawn_pos, bc_core::constants::PLAYER1_SPAWN);
    assert_eq!(single[0].control, bindings.players[0]);

    let multi = player_configs(true, &bindings);
    assert_eq!(multi.len(), 2);
    assert_eq!(multi[1].color, TankColor::Green);
    assert_eq!(multi[1].spawn_pos, bc_core::constants::PLAYER2_SPAWN);
    assert_eq!(multi[1].control, bindings.players[1]);
}

#[test]
fn test_stage_sequence_builtin_then_custom() {
    let registry = StageRegistry::builtin().expect("built-in stages");
    let plain = stage_sequence(&registry, &[]);
    assert_eq!(plain.len(), registry.len());
    assert_eq!(plain[0].name, "1");
    let mut custom = registry.stages()[0].clone();
    custom.name = String::from("custom");
    custom.custom = true;
    let with_custom = stage_sequence(&registry, &[custom]);
    assert_eq!(with_custom.len(), plain.len() + 1);
    assert_eq!(with_custom.last().unwrap().name, "custom");
}

#[test]
fn test_start_stage_index_falls_back_to_first() {
    let stages = vec![stage("1"), stage("2")];
    assert_eq!(start_stage_index(&stages, Some("2")), 1);
    assert_eq!(start_stage_index(&stages, Some("missing")), 0);
    assert_eq!(start_stage_index(&stages, None), 0);
}

#[test]
fn test_statistics_view_conversion() {
    let mut session = session();
    assert_eq!(statistics_view(&session, 100), None);
    session.statistics_animation = Some(StatisticsAnimation::new(
        String::from("Stage 1"),
        &[empty_counts(0)],
        vec![false],
    ));
    let view = statistics_view(&session, 1234).expect("statistics view");
    assert_eq!(view.stage_name, "Stage 1");
    assert_eq!(view.hi_score, 1234);
    assert_eq!(view.scores, vec![0]);
    assert_eq!(view.counts, vec![[-1, -1, -1, -1]]);
    assert_eq!(view.autopilot, vec![false]);
    assert!(!view.show_total);
}

#[test]
fn test_mounts_battle_route() {
    let app = test_app(battle_route("1", false));
    let slot = app.world().non_send::<BattleSlot>();
    let battle = slot.battle.as_ref().expect("battle mounted");
    assert_eq!(battle.session.players.len(), 1);
    assert_eq!(battle.controls.len(), 1);
    assert_eq!(battle.last_synced_stage, "1");
    assert_eq!(battle.session.phase(), SessionPhase::Enter);
}

#[test]
fn test_mounts_two_players() {
    let app = test_app(battle_route("1", true));
    let slot = app.world().non_send::<BattleSlot>();
    let battle = slot.battle.as_ref().expect("battle mounted");
    assert_eq!(battle.session.players.len(), 2);
    assert_eq!(battle.session.players[1].color, TankColor::Green);
    assert_eq!(battle.controls.len(), 2);
}

#[test]
fn test_canonicalizes_missing_stage() {
    let mut app = test_app(Route::Battle {
        stage_name: None,
        multi: false,
    });
    assert_eq!(current_route(&app), battle_route("1", false));
    app.update();
    assert_eq!(current_route(&app), battle_route("1", false));
}

#[test]
fn test_external_stage_change_restarts() {
    let mut app = test_app(battle_route("1", false));
    app.world_mut()
        .resource_mut::<RouteHistory>()
        .replace(battle_route("2", false));
    app.update();
    let slot = app.world().non_send::<BattleSlot>();
    let battle = slot.battle.as_ref().expect("battle mounted");
    assert_eq!(battle.last_synced_stage, "2");
    assert_eq!(battle.run, 1);
}

#[test]
fn test_stage_progression_replaces_route() {
    let mut app = test_app(battle_route("1", false));
    {
        let mut slot = app.world_mut().non_send_mut::<BattleSlot>();
        let battle = slot.battle.as_mut().expect("battle mounted");
        battle.session.stage_index = 1;
    }
    app.update();
    assert_eq!(current_route(&app), battle_route("2", false));
    let slot = app.world().non_send::<BattleSlot>();
    let battle = slot.battle.as_ref().expect("battle mounted");
    assert_eq!(battle.last_synced_stage, "2");
    assert_eq!(battle.run, 0, "the game's own route change never restarts");
}

#[test]
fn test_ended_commits_once_and_routes_to_gameover() {
    let mut app = test_app(battle_route("1", false));
    {
        let mut slot = app.world_mut().non_send_mut::<BattleSlot>();
        slot.battle
            .as_mut()
            .expect("battle mounted")
            .session
            .enter_phase(SessionPhase::Ended);
    }
    app.update();
    let last = app
        .world()
        .resource::<UiStore>()
        .last_game
        .clone()
        .expect("game committed");
    assert_eq!(last.result.stage_name, "1");
    assert!(!last.result.cleared);
    assert_eq!(last.result.scores, vec![0]);
    assert_eq!(last.result.autopilot, vec![false]);
    assert_eq!(current_route(&app), Route::GameOver { multi: false });
    assert!(app.world().non_send::<BattleSlot>().battle.is_none());
}

#[test]
fn test_unmount_drops_session_and_resets_pause() {
    let mut app = test_app(battle_route("1", false));
    app.world_mut().resource_mut::<Paused>().0 = true;
    app.world_mut()
        .resource_mut::<RouteHistory>()
        .replace(Route::Title);
    app.update();
    assert!(app.world().non_send::<BattleSlot>().battle.is_none());
    assert!(!app.world().resource::<Paused>().0);
    assert!(
        app.world().resource::<HudView>().hud_visible,
        "preview restored"
    );
}

#[test]
fn test_escape_toggles_battle_pause() {
    let mut app = test_app(battle_route("1", false));
    escape(&mut app);
    app.update();
    assert!(app.world().resource::<Paused>().0);
    assert!(app
        .world()
        .non_send::<BattleSlot>()
        .battle
        .as_ref()
        .expect("battle mounted")
        .pause_menu
        .is_some());
    escape(&mut app);
    app.update();
    assert!(!app.world().resource::<Paused>().0);
    assert!(app
        .world()
        .non_send::<BattleSlot>()
        .battle
        .as_ref()
        .expect("battle mounted")
        .pause_menu
        .is_none());
}

#[test]
fn test_escape_does_nothing_after_end() {
    let mut app = test_app(battle_route("1", false));
    {
        let mut slot = app.world_mut().non_send_mut::<BattleSlot>();
        slot.battle
            .as_mut()
            .expect("battle mounted")
            .session
            .enter_phase(SessionPhase::Ended);
    }
    escape(&mut app);
    app.update();
    assert!(!app.world().resource::<Paused>().0);
}

#[test]
fn test_pause_plays_sound() {
    let mut app = test_app(battle_route("1", false));
    let handle: Handle<AudioSource> = Handle::default();
    app.world_mut()
        .resource_mut::<AudioManager>()
        .register(bc_core::types::SoundName::Pause, handle.clone());
    escape(&mut app);
    app.update();
    let world = app.world_mut();
    let mut query = world.query::<&AudioPlayer<AudioSource>>();
    let voices: Vec<Handle<AudioSource>> =
        query.iter(world).map(|player| player.0.clone()).collect();
    assert_eq!(voices, vec![handle]);
}

#[test]
fn test_pause_menu_keyboard_navigation() {
    let mut app = test_app(battle_route("1", false));
    escape(&mut app);
    app.update();
    let press = |app: &mut App, key| {
        {
            let mut input = app.world_mut().resource_mut::<ButtonInput<PhysicalKey>>();
            input.press(key);
        }
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<PhysicalKey>>()
            .release(key);
        app.world_mut()
            .resource_mut::<ButtonInput<PhysicalKey>>()
            .clear();
    };
    press(&mut app, PhysicalKey::ArrowDown);
    assert_eq!(
        app.world()
            .non_send::<BattleSlot>()
            .battle
            .as_ref()
            .unwrap()
            .pause_menu
            .unwrap()
            .index(),
        1
    );
    press(&mut app, PhysicalKey::ArrowUp);
    press(&mut app, PhysicalKey::ArrowUp);
    assert_eq!(
        app.world()
            .non_send::<BattleSlot>()
            .battle
            .as_ref()
            .unwrap()
            .pause_menu
            .unwrap()
            .index(),
        3
    );
}

#[test]
fn test_pause_menu_mouse_restarts() {
    let mut app = test_app(battle_route("1", false));
    escape(&mut app);
    app.update();
    app.world_mut().write_message(CursorMoved {
        window: Entity::PLACEHOLDER,
        position: Vec2::new(128.0, 180.0),
        delta: Some(Vec2::ZERO),
    });
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    let slot = app.world().non_send::<BattleSlot>();
    let battle = slot.battle.as_ref().expect("battle mounted");
    assert_eq!(battle.run, 1, "clicking restart stage rebuilds the battle");
    assert!(!app.world().resource::<Paused>().0);
}

#[test]
fn test_pause_leave_actions_replace_route() {
    let mut app = test_app(battle_route("1", false));
    escape(&mut app);
    app.update();
    app.world_mut().resource_mut::<PendingPauseAction>().0 = Some(PauseItem::StageSelect);
    app.update();
    assert_eq!(
        current_route(&app),
        Route::ChooseStage {
            stage_name: Some(String::from("1")),
            multi: false,
        }
    );
    assert!(app.world().non_send::<BattleSlot>().battle.is_none());
}

#[test]
fn test_statistics_overlay_mounts_and_unmounts() {
    let mut app = test_app(battle_route("1", false));
    {
        let mut slot = app.world_mut().non_send_mut::<BattleSlot>();
        let battle = slot.battle.as_mut().expect("battle mounted");
        battle.session.statistics_animation = Some(StatisticsAnimation::new(
            String::from("Stage 1"),
            &[empty_counts(0)],
            vec![false],
        ));
        battle.session.enter_phase(SessionPhase::Statistics);
    }
    app.update();
    assert!(app.world().resource::<StatisticsOverlay>().view.is_some());
    {
        let world = app.world_mut();
        let mut query = world.query_filtered::<&Visibility, With<StatisticsLayer>>();
        let visibility = *query.single(world).expect("statistics layer");
        assert_eq!(visibility, Visibility::Visible);
    }
    {
        let mut slot = app.world_mut().non_send_mut::<BattleSlot>();
        let battle = slot.battle.as_mut().expect("battle mounted");
        battle.session.statistics_animation = None;
        battle.session.enter_phase(SessionPhase::Playing);
    }
    app.update();
    assert!(app.world().resource::<StatisticsOverlay>().view.is_none());
    let world = app.world_mut();
    let mut query = world.query_filtered::<&Visibility, With<StatisticsLayer>>();
    assert_eq!(
        *query.single(world).expect("statistics layer"),
        Visibility::Hidden
    );
}

#[test]
fn test_snapshot_mirrors_scene_entities() {
    let mut app = test_app(battle_route("1", false));
    {
        let mut slot = app.world_mut().non_send_mut::<BattleSlot>();
        let session = &mut slot.battle.as_mut().expect("battle mounted").session;
        session.load_stage();
        if let Some(mut scene) = session.scene.take() {
            scene.start(&mut session.players);
            session.scene = Some(scene);
        }
    }
    app.update();
    let stage = app.world().resource::<StageView>();
    let snapshot = stage.snapshot.as_ref().expect("snapshot mounted");
    assert!(snapshot.tanks.is_empty(), "the tank is still spawning");
    assert_eq!(snapshot.flickers.len(), 1, "the player spawn flicker");

    {
        let mut slot = app.world_mut().non_send_mut::<BattleSlot>();
        let session = &mut slot.battle.as_mut().expect("battle mounted").session;
        if let Some(mut scene) = session.scene.take() {
            scene.update_flickers(100_000.0);
            session.scene = Some(scene);
        }
    }
    app.update();
    let stage = app.world().resource::<StageView>();
    let snapshot = stage.snapshot.as_ref().expect("snapshot mounted");
    assert_eq!(snapshot.tanks.len(), 1, "the spawned tank is mirrored");
}

#[test]
fn test_stage_advance_remounts_the_new_scene() {
    let mut app = test_app(battle_route("1", false));
    {
        let mut slot = app.world_mut().non_send_mut::<BattleSlot>();
        let battle = slot.battle.as_mut().expect("battle mounted");
        battle.session.load_stage();
    }
    app.update();
    {
        let slot = app.world().non_send::<BattleSlot>();
        let battle = slot.battle.as_ref().expect("battle mounted");
        assert_eq!(battle.mounted_scene, Some((0, 1)));
    }
    {
        let mut slot = app.world_mut().non_send_mut::<BattleSlot>();
        let battle = slot.battle.as_mut().expect("battle mounted");
        battle.session.stage_index = 1;
        battle.session.load_stage();
    }
    app.update();
    let slot = app.world().non_send::<BattleSlot>();
    let battle = slot.battle.as_ref().expect("battle mounted");
    assert_eq!(
        battle.mounted_scene,
        Some((0, 2)),
        "the new stage scene must remount"
    );
}

#[test]
fn test_running_loop_loads_stage_and_shows_hud() {
    let mut app = test_app(battle_route("1", false));
    for _ in 0..130 {
        app.update();
    }
    let slot = app.world().non_send::<BattleSlot>();
    let battle = slot.battle.as_ref().expect("battle mounted");
    assert!(battle.session.scene.is_some());
    assert_eq!(battle.session.phase(), SessionPhase::Playing);
    assert!(app.world().resource::<HudView>().hud_visible);
    let stage = app.world().resource::<StageView>();
    let snapshot = stage.snapshot.as_ref().expect("snapshot mounted");
    assert!(!snapshot.tanks.is_empty() || !snapshot.flickers.is_empty());
}

#[test]
fn test_pause_title_action_replaces_route() {
    let mut app = test_app(battle_route("1", false));
    escape(&mut app);
    app.update();
    app.world_mut().resource_mut::<PendingPauseAction>().0 = Some(PauseItem::Title);
    app.update();
    assert_eq!(current_route(&app), Route::Title);
    assert!(app.world().non_send::<BattleSlot>().battle.is_none());
}

#[test]
fn test_overlay_z_order() {
    let [statistics, hud, pause] = overlay_z_order();
    assert!(statistics < hud);
    assert!(hud < pause);
}
