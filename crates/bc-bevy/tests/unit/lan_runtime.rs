use std::time::Duration;

use super::*;
use bc_core::map::{ParsedStage, TerrainMap};
use bc_lan::{FrameMessage, RoomInfo, ServerMessage};
use bevy::input::keyboard::{Key, NativeKey};
use bevy::time::TimeUpdateStrategy;
use bevy::transform::TransformPlugin;

use crate::audio::SoundPlugin;
use crate::input::InputPlugin;
use crate::render::RenderPlugin;
use crate::screens::battle::BattlePlugin;
use crate::screens::pause::MenuKey;
use crate::store::StorePlugin;

#[derive(Default)]
struct SilentAudio;

impl AudioPort for SilentAudio {
    fn play(&mut self, _name: SoundName) {}
}

fn stage(name: &str) -> ParsedStage {
    ParsedStage {
        name: String::from(name),
        difficulty: 1,
        terrain: TerrainMap::new(),
        bots: Vec::new(),
    }
}

fn test_runtime() -> LanRuntime {
    let mut runtime = LanRuntime::new();
    runtime.set_stages(vec![stage("1"), stage("2")]);
    runtime
}

fn hello_text() -> String {
    ron::to_string(&ServerMessage::Hello {
        lan_urls: vec![String::from("127.0.0.1:8080")],
    })
    .expect("hello message")
}

fn rooms_text(rooms: Vec<RoomInfo>) -> String {
    ron::to_string(&ServerMessage::Rooms { rooms }).expect("rooms message")
}

fn room_text(room: &RoomInfo, role: Role) -> String {
    ron::to_string(&ServerMessage::Room {
        room: room.clone(),
        role,
    })
    .expect("room message")
}

fn open_lobby(runtime: &mut LanRuntime, history: &mut RouteHistory) {
    runtime.sync_route(history, &[]);
    let out = runtime.handle_text(&hello_text(), history);
    assert!(out.frames.is_empty());
    assert_eq!(runtime.client().state().status, LanStatus::Open);
}

fn key_event(code: PhysicalKey, state: ButtonState) -> KeyboardInput {
    KeyboardInput {
        key_code: code,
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
        LanRuntimePlugin,
    ));
    app.insert_non_send(LanTransport::manual());
    app.update();
    app
}

fn lobby_layer_visibility(app: &mut App) -> Visibility {
    let world = app.world_mut();
    let mut query = world.query_filtered::<&Visibility, With<LobbyLayer>>();
    *query.single(world).expect("lobby layer")
}

fn current_route(app: &App) -> Route {
    app.world()
        .resource::<RouteHistory>()
        .current()
        .cloned()
        .expect("a route")
}

#[test]
fn test_route_lifecycle_connects_and_disconnects() {
    let mut runtime = LanRuntime::new();
    let mut history = RouteHistory::new(Route::Lobby {
        view: LobbyView::List,
    });
    let out = runtime.sync_route(&mut history, &[]);
    assert!(out.connect);
    assert!(runtime.in_lobby());
    assert_eq!(runtime.client().state().status, LanStatus::Connecting);
    assert!(!runtime.stages().is_empty());

    history.replace(Route::Lobby {
        view: LobbyView::Room,
    });
    runtime.sync_route(&mut history, &[]);
    assert_eq!(
        history.current(),
        Some(&Route::Lobby {
            view: LobbyView::List
        })
    );

    history.replace(Route::Title);
    let out = runtime.sync_route(&mut history, &[]);
    assert!(out.disconnect);
    assert!(out.reset_views);
    assert!(!runtime.in_lobby());
    assert_eq!(runtime.client().state().status, LanStatus::Closed);
    assert!(runtime.battle().is_none());

    history.replace(Route::Lobby {
        view: LobbyView::List,
    });
    let out = runtime.sync_route(&mut history, &[]);
    assert!(out.connect);
    assert!(runtime.in_lobby());
}

#[test]
fn test_room_membership_drives_route() {
    let mut runtime = test_runtime();
    let mut history = RouteHistory::new(Route::Lobby {
        view: LobbyView::List,
    });
    open_lobby(&mut runtime, &mut history);

    let room = RoomInfo {
        id: 7,
        name: String::from("alpha"),
        stage: String::from("1"),
        players: 1,
        playing: false,
    };
    let out = runtime.handle_text(&room_text(&room, Role::Host), &mut history);
    assert!(out.frames.is_empty());
    assert_eq!(runtime.lobby().page, LobbyPage::Room);
    assert_eq!(
        history.current(),
        Some(&Route::Lobby {
            view: LobbyView::Room
        })
    );

    let closed = ron::to_string(&ServerMessage::RoomClosed).expect("closed message");
    runtime.handle_text(&closed, &mut history);
    assert_eq!(runtime.lobby().page, LobbyPage::List);
    assert_eq!(
        history.current(),
        Some(&Route::Lobby {
            view: LobbyView::List
        })
    );
    assert!(runtime.client().state().room.is_none());
}

#[test]
fn test_lobby_keys_navigate_and_join() {
    let mut runtime = test_runtime();
    let mut history = RouteHistory::new(Route::Lobby {
        view: LobbyView::List,
    });
    open_lobby(&mut runtime, &mut history);

    let out = runtime.lobby_key(LobbyKey::Confirm, &mut history);
    assert!(out.frames.is_empty());
    assert_eq!(runtime.lobby().page, LobbyPage::Create);
    assert_eq!(
        history.current(),
        Some(&Route::Lobby {
            view: LobbyView::Create
        })
    );

    runtime.lobby_key(LobbyKey::Back, &mut history);
    assert_eq!(runtime.lobby().page, LobbyPage::List);
    assert_eq!(
        history.current(),
        Some(&Route::Lobby {
            view: LobbyView::List
        })
    );

    let room = RoomInfo {
        id: 5,
        name: String::from("bravo"),
        stage: String::from("1"),
        players: 1,
        playing: false,
    };
    runtime.handle_text(&rooms_text(vec![room]), &mut history);
    runtime.lobby_key(LobbyKey::Up, &mut history);
    assert_eq!(runtime.lobby().list_focus, ListFocus::Room(5));
    let out = runtime.lobby_key(LobbyKey::Confirm, &mut history);
    assert_eq!(out.frames.len(), 1);
    assert!(out.frames[0].contains("join"));

    runtime.lobby_key(LobbyKey::Back, &mut history);
    assert_eq!(history.current(), Some(&Route::Title));
    assert!(!runtime.in_lobby());
    assert_eq!(runtime.client().state().status, LanStatus::Closed);
}

#[test]
fn test_create_form_name_keys() {
    let mut runtime = test_runtime();
    let mut history = RouteHistory::new(Route::Lobby {
        view: LobbyView::List,
    });
    open_lobby(&mut runtime, &mut history);
    runtime.apply_action(LobbyAction::Navigate(LobbyPage::Create), &mut history);
    runtime.lobby.create.focus = CreateFocus::Name;
    runtime.lobby_key(LobbyKey::Confirm, &mut history);
    assert!(runtime.create_editing());

    runtime.create_name_key(NameKey::Char('a'));
    runtime.create_name_key(NameKey::Char('b'));
    assert_eq!(runtime.lobby().create.name, "ab");
    runtime.create_name_key(NameKey::Backspace);
    assert_eq!(runtime.lobby().create.name, "a");
    runtime.create_name_key(NameKey::Enter);
    assert!(!runtime.create_editing());

    runtime.lobby.create.focus = CreateFocus::Create;
    let out = runtime.lobby_key(LobbyKey::Confirm, &mut history);
    assert_eq!(out.frames.len(), 1);
    assert!(out.frames[0].contains("create"));
}

#[test]
fn test_host_battle_pause_and_present() {
    let mut runtime = test_runtime();
    let mut history = RouteHistory::new(Route::Lobby {
        view: LobbyView::List,
    });
    open_lobby(&mut runtime, &mut history);
    let room = RoomInfo {
        id: 1,
        name: String::from("alpha"),
        stage: String::from("1"),
        players: 2,
        playing: false,
    };
    runtime.handle_text(&room_text(&room, Role::Host), &mut history);
    let out = runtime.apply_action(LobbyAction::Start, &mut history);
    assert_eq!(out.frames.len(), 2);
    assert!(runtime.client().state().playing);

    let bindings = Bindings::default();
    let out = runtime.sync_battle_mount(0.0, &bindings, Some(9));
    assert!(out.reset_views);
    assert!(matches!(runtime.battle(), Some(LanBattle::Host(_))));

    let mut stage_view = StageView::default();
    let mut hud = HudView::default();
    let mut statistics = StatisticsOverlay::default();
    let mut pause = PauseOverlay::default();
    let out = runtime.present_battle(
        &mut stage_view,
        &mut hud,
        &mut statistics,
        &mut pause,
        20000,
        &mut history,
    );
    assert_eq!(out.frames.len(), 1);
    assert!(!runtime.local_pause_owned());

    let out = runtime.battle_escape();
    assert_eq!(out.frames.len(), 1);
    assert_eq!(out.sounds, vec![SoundName::Pause]);
    assert!(runtime.local_pause_owned());
    runtime.present_battle(
        &mut stage_view,
        &mut hud,
        &mut statistics,
        &mut pause,
        20000,
        &mut history,
    );
    assert!(pause.menu.is_some());
    assert!(pause.notice.is_none());

    assert!(runtime
        .battle_pause_key(MenuKey::Down, &mut history)
        .frames
        .is_empty());
    assert!(runtime
        .battle_pause_key(MenuKey::Up, &mut history)
        .frames
        .is_empty());
    let out = runtime.battle_pause_key(MenuKey::Confirm, &mut history);
    assert_eq!(out.frames.len(), 1);
    assert_eq!(out.sounds, vec![SoundName::Pause]);
    assert!(!runtime.local_pause_owned());
    runtime.present_battle(
        &mut stage_view,
        &mut hud,
        &mut statistics,
        &mut pause,
        20000,
        &mut history,
    );
    assert!(pause.menu.is_none());

    let mut silent = SilentAudio;
    runtime.host_step(&mut silent);
    let out = runtime.present_battle(
        &mut stage_view,
        &mut hud,
        &mut statistics,
        &mut pause,
        20000,
        &mut history,
    );
    assert_eq!(out.frames.len(), 1);
}

#[test]
fn test_guest_battle_input_pause_and_end() {
    let mut runtime = test_runtime();
    let mut history = RouteHistory::new(Route::Lobby {
        view: LobbyView::List,
    });
    open_lobby(&mut runtime, &mut history);
    let room = RoomInfo {
        id: 1,
        name: String::from("alpha"),
        stage: String::from("1"),
        players: 2,
        playing: true,
    };
    runtime.handle_text(&room_text(&room, Role::Guest), &mut history);
    let start = PeerWire::start("1").encode().expect("start message");
    runtime.handle_text(&start, &mut history);
    assert!(runtime.client().state().playing);
    assert!(runtime.client().mirror().is_some());

    let bindings = Bindings::default();
    let out = runtime.sync_battle_mount(1000.0, &bindings, None);
    assert!(out.reset_views);
    assert!(matches!(runtime.battle(), Some(LanBattle::Guest(_))));

    assert!(runtime.battle_apply_key(PhysicalKey::KeyW, true));
    let out = runtime.guest_advance_input(1050.0);
    assert_eq!(out.frames.len(), 2);

    let paused = PeerWire::paused(Some(Role::Host))
        .encode()
        .expect("paused message");
    let out = runtime.handle_text(&paused, &mut history);
    assert_eq!(out.sounds, vec![SoundName::Pause]);
    assert!(!runtime.battle_apply_key(PhysicalKey::KeyW, false));
    assert!(runtime.guest_advance_input(1150.0).frames.is_empty());

    let mut stage_view = StageView::default();
    let mut hud = HudView::default();
    let mut statistics = StatisticsOverlay::default();
    let mut pause = PauseOverlay::default();
    runtime.present_battle(
        &mut stage_view,
        &mut hud,
        &mut statistics,
        &mut pause,
        20000,
        &mut history,
    );
    assert!(pause.notice.is_some());
    assert!(pause.menu.is_none());
    assert!(!runtime.local_pause_owned());

    let result = LanResult {
        stage_name: String::from("1"),
        scores: vec![100, 200],
        cleared: false,
    };
    let end = PeerWire::end(result.clone()).encode().expect("end message");
    let out = runtime.handle_text(&end, &mut history);
    assert_eq!(out.result, Some(result));
    assert!(out.reset_views);
    assert!(runtime.battle().is_none());
    assert!(!runtime.client().state().playing);
    assert!(runtime.client().state().last_result.is_some());
    assert_eq!(
        history.current(),
        Some(&Route::Lobby {
            view: LobbyView::Room
        })
    );
}

#[test]
fn test_guest_end_updates_hi_score_without_last_game() {
    let mut runtime = test_runtime();
    let mut history = RouteHistory::new(Route::Lobby {
        view: LobbyView::List,
    });
    open_lobby(&mut runtime, &mut history);
    let room = RoomInfo {
        id: 7,
        name: String::from("room 7"),
        stage: String::from("3"),
        players: 2,
        playing: false,
    };
    runtime.handle_text(&room_text(&room, Role::Guest), &mut history);
    let start = PeerWire::start("3").encode().expect("start message");
    let out = runtime.handle_text(&start, &mut history);
    assert!(out.result.is_none());
    assert!(runtime.client().state().playing);
    assert!(runtime.client().mirror().is_some());

    let bindings = Bindings::default();
    let out = runtime.sync_battle_mount(1000.0, &bindings, None);
    assert!(out.reset_views);
    assert!(matches!(runtime.battle(), Some(LanBattle::Guest(_))));

    let frame = PeerWire::frame(FrameMessage {
        scene: None,
        sounds: vec![SoundName::StageStart],
        ..FrameMessage::default()
    })
    .encode()
    .expect("frame message");
    let out = runtime.handle_text(&frame, &mut history);
    assert!(out.frames.is_empty());
    let mirror = runtime.client().mirror().expect("mirror");
    assert_eq!(mirror.frames(), 1);
    assert_eq!(mirror.frame_mirror().sounds, vec![SoundName::StageStart]);

    let result = LanResult {
        stage_name: String::from("4"),
        scores: vec![1200, 300],
        cleared: false,
    };
    let end = PeerWire::end(result.clone()).encode().expect("end message");
    let out = runtime.handle_text(&end, &mut history);
    assert_eq!(out.result, Some(result.clone()));
    assert!(out.reset_views);
    assert!(runtime.battle().is_none());
    assert!(!runtime.client().state().playing);
    assert_eq!(
        runtime.client().state().room.as_ref().map(|room| room.id),
        Some(7)
    );
    assert_eq!(runtime.client().state().last_result, Some(result));
    assert!(runtime.client().mirror().is_none());

    let mut transport = LanTransport::manual();
    let mut audio = AudioManager::default();
    let mut store = UiStore {
        hi_score: 1000,
        ..UiStore::default()
    };
    let mut stage_view = StageView::default();
    let mut hud = HudView::default();
    let mut statistics = StatisticsOverlay::default();
    let mut pause = PauseOverlay::default();
    apply_lan_output(
        out,
        &mut transport,
        &mut audio,
        &mut store,
        &mut stage_view,
        &mut hud,
        &mut statistics,
        &mut pause,
    );
    assert_eq!(store.hi_score, 1200);
    assert!(store.last_game.is_none());
}

#[test]
fn test_host_finish_records_result_output() {
    let mut runtime = test_runtime();
    let mut history = RouteHistory::new(Route::Lobby {
        view: LobbyView::List,
    });
    open_lobby(&mut runtime, &mut history);
    let room = RoomInfo {
        id: 1,
        name: String::from("alpha"),
        stage: String::from("1"),
        players: 2,
        playing: false,
    };
    runtime.handle_text(&room_text(&room, Role::Host), &mut history);
    runtime.apply_action(LobbyAction::Start, &mut history);

    let result = LanResult {
        stage_name: String::from("1"),
        scores: vec![15000, 25000],
        cleared: true,
    };
    let out = runtime.finish_host(result.clone(), &mut history);
    let frames_len = out.frames.len();
    assert!(frames_len >= 2);
    assert_eq!(out.result, Some(result.clone()));
    assert!(out.reset_views);
    assert!(runtime.battle().is_none());
    assert!(!runtime.client().state().playing);
    assert_eq!(runtime.client().state().last_result, Some(result));

    let mut transport = LanTransport::manual();
    let mut audio = AudioManager::default();
    let mut store = UiStore::default();
    let mut stage_view = StageView::default();
    let mut hud = HudView::default();
    let mut statistics = StatisticsOverlay::default();
    let mut pause = PauseOverlay {
        notice: Some(String::from("stale")),
        ..PauseOverlay::default()
    };
    apply_lan_output(
        out,
        &mut transport,
        &mut audio,
        &mut store,
        &mut stage_view,
        &mut hud,
        &mut statistics,
        &mut pause,
    );
    assert_eq!(store.hi_score, 25000);
    assert!(store.last_game.is_none());
    assert_eq!(transport.sent().len(), frames_len);
    assert!(transport.sent().iter().any(|text| text.contains("end")));
    assert!(pause.notice.is_none());
}

#[test]
fn test_connection_lost_resets_battle() {
    let mut runtime = test_runtime();
    let mut history = RouteHistory::new(Route::Lobby {
        view: LobbyView::List,
    });
    open_lobby(&mut runtime, &mut history);
    let room = RoomInfo {
        id: 1,
        name: String::from("alpha"),
        stage: String::from("1"),
        players: 2,
        playing: false,
    };
    runtime.handle_text(&room_text(&room, Role::Host), &mut history);
    runtime.apply_action(LobbyAction::Start, &mut history);
    runtime.sync_battle_mount(0.0, &Bindings::default(), Some(3));
    assert!(runtime.battle().is_some());

    let out = runtime.connection_lost(&mut history);
    assert!(out.disconnect);
    assert!(out.reset_views);
    assert!(runtime.battle().is_none());
    assert!(runtime.in_lobby());
    assert_eq!(runtime.client().state().status, LanStatus::Closed);
    assert_eq!(
        runtime.client().state().notice.as_deref(),
        Some("connection lost")
    );
    assert_eq!(
        history.current(),
        Some(&Route::Lobby {
            view: LobbyView::List
        })
    );
}

#[test]
fn test_runtime_plugin_bakes_and_hides_lobby() {
    let mut app = test_app(Route::Lobby {
        view: LobbyView::List,
    });
    assert!(app.world().get_resource::<RelayHost>().is_some());
    assert_eq!(lobby_layer_visibility(&mut app), Visibility::Visible);
    assert_eq!(app.world().non_send::<LanTransport>().connects(), 1);
    assert!(app.world().non_send::<LanRuntime>().in_lobby());
    assert!(app.world().resource::<LobbyRender>().image.is_some());

    app.world_mut()
        .non_send_mut::<LanTransport>()
        .push_incoming(TransportEvent::Text(hello_text()));
    app.update();
    assert_eq!(
        app.world().non_send::<LanRuntime>().client().state().status,
        LanStatus::Open
    );

    let room = RoomInfo {
        id: 1,
        name: String::from("alpha"),
        stage: String::from("1"),
        players: 2,
        playing: false,
    };
    app.world_mut()
        .non_send_mut::<LanTransport>()
        .push_incoming(TransportEvent::Text(room_text(&room, Role::Host)));
    app.update();
    assert_eq!(
        current_route(&app),
        Route::Lobby {
            view: LobbyView::Room
        }
    );
    assert_eq!(lobby_layer_visibility(&mut app), Visibility::Visible);

    app.world_mut()
        .write_message(key_event(PhysicalKey::Enter, ButtonState::Pressed));
    app.update();
    {
        let runtime = app.world().non_send::<LanRuntime>();
        assert!(runtime.client().state().playing);
        assert!(matches!(runtime.battle(), Some(LanBattle::Host(_))));
    }
    assert!(app
        .world()
        .non_send::<LanTransport>()
        .sent()
        .iter()
        .any(|text| text.contains("start")));
    assert_eq!(lobby_layer_visibility(&mut app), Visibility::Hidden);

    app.world_mut()
        .resource_mut::<RouteHistory>()
        .replace(Route::Title);
    app.update();
    {
        let runtime = app.world().non_send::<LanRuntime>();
        assert!(!runtime.in_lobby());
        assert!(runtime.battle().is_none());
        assert_eq!(runtime.client().state().status, LanStatus::Closed);
    }
    assert_eq!(lobby_layer_visibility(&mut app), Visibility::Hidden);
    assert!(app.world().non_send::<LanTransport>().disconnects() >= 1);
}

#[test]
fn test_lan_transport_manual_seam() {
    let mut transport = LanTransport::manual();
    assert_eq!(transport.mode(), LanTransportMode::Manual);
    transport.connect();
    assert_eq!(transport.connects(), 1);
    transport.send(String::from("frame"));
    assert_eq!(transport.sent(), &[String::from("frame")]);
    assert_eq!(transport.drain_sent(), vec![String::from("frame")]);
    assert!(transport.sent().is_empty());
    transport.push_incoming(TransportEvent::Closed);
    assert_eq!(transport.poll(), Some(TransportEvent::Closed));
    assert_eq!(transport.poll(), None);
    transport.disconnect();
    assert_eq!(transport.disconnects(), 1);
    assert_eq!(LanTransport::tcp().mode(), LanTransportMode::Tcp);
}
