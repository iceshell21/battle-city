use super::*;
use bc_core::map::{StageRegistry, TerrainMap};
use bc_lan::{CreateFocus, LanResult, LobbyAction, LobbyKey, NameKey, Role, RoomInfo};
use bevy::input::keyboard::KeyboardInput;

fn baseline() -> PixelCanvas {
    let mut canvas = PixelCanvas::new(256, 240);
    canvas.rect(0, 0, 256, 240, SCREEN_BACKGROUND);
    canvas
}

fn open_state() -> LanState {
    LanState {
        status: LanStatus::Open,
        lan_urls: vec![String::from("192.168.1.5:8080")],
        rooms: vec![
            RoomInfo {
                id: 1,
                name: String::from("alpha"),
                stage: String::from("1"),
                players: 1,
                playing: false,
            },
            RoomInfo {
                id: 2,
                name: String::from("bravo"),
                stage: String::from("2"),
                players: 2,
                playing: true,
            },
        ],
        ..LanState::default()
    }
}

fn key_event(code: PhysicalKey, logical: Key) -> KeyboardInput {
    KeyboardInput {
        key_code: code,
        logical_key: logical,
        state: bevy::input::ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    }
}

#[test]
fn test_render_every_lobby_page() {
    let atlas = SpriteAtlas::default();
    let lobby = Lobby::new();
    let baseline = baseline();
    let closed = LanState::default();
    let connection =
        render_lobby_canvas(LobbyScreen::Connection, &lobby, &closed, &[], &atlas, true);
    assert_eq!(connection.width(), 256);
    assert_eq!(connection.height(), 240);
    assert_ne!(connection, baseline);

    let open = open_state();
    let list = render_lobby_canvas(LobbyScreen::List, &lobby, &open, &[], &atlas, true);
    assert_ne!(list, baseline);

    let mut create_lobby = Lobby::new();
    create_lobby.create.name = String::from("room");
    create_lobby.create.editing = true;
    let create = render_lobby_canvas(LobbyScreen::Create, &create_lobby, &open, &[], &atlas, true);
    assert_ne!(create, baseline);

    let mut room_state = open.clone();
    room_state.room = Some(RoomInfo {
        id: 1,
        name: String::from("alpha"),
        stage: String::from("1"),
        players: 2,
        playing: false,
    });
    room_state.role = Some(Role::Host);
    room_state.last_result = Some(LanResult {
        stage_name: String::from("1"),
        scores: vec![100, 200],
        cleared: false,
    });
    let room = render_lobby_canvas(LobbyScreen::Room, &lobby, &room_state, &[], &atlas, true);
    assert_ne!(room, baseline);
    let hidden = render_lobby_canvas(LobbyScreen::Room, &lobby, &room_state, &[], &atlas, false);
    assert_ne!(room, hidden);
}

#[test]
fn test_render_create_page_with_stage_preview() {
    let registry = StageRegistry::builtin().expect("builtin stages");
    let stages = crate::screens::battle::stage_sequence(&registry, &[]);
    let mut lobby = Lobby::new();
    lobby.create.stage_index = 0;
    lobby.create.focus = CreateFocus::Stage;
    let state = open_state();
    let atlas = SpriteAtlas::default();
    let canvas = render_lobby_canvas(LobbyScreen::Create, &lobby, &state, &stages, &atlas, true);
    assert_ne!(canvas, baseline());
}

#[test]
fn test_map_lobby_keys_and_route_pages() {
    assert_eq!(lobby_key_from_menu(MenuKey::Up), LobbyKey::Up);
    assert_eq!(lobby_key_from_menu(MenuKey::Down), LobbyKey::Down);
    assert_eq!(lobby_key_from_menu(MenuKey::Left), LobbyKey::Left);
    assert_eq!(lobby_key_from_menu(MenuKey::Right), LobbyKey::Right);
    assert_eq!(lobby_key_from_menu(MenuKey::Confirm), LobbyKey::Confirm);
    assert_eq!(lobby_key_from_menu(MenuKey::Back), LobbyKey::Back);
    for page in [LobbyPage::List, LobbyPage::Create, LobbyPage::Room] {
        assert_eq!(lobby_view_page(page_view(page)), page);
    }
}

#[test]
fn test_connection_page_keys() {
    let mut lobby = Lobby::new();
    let state = LanState::default();
    assert_eq!(
        lobby.handle_key(LobbyKey::Confirm, &state, &[]),
        LobbyAction::Connect
    );
    assert_eq!(
        lobby.handle_key(LobbyKey::Right, &state, &[]),
        LobbyAction::None
    );
    assert_eq!(lobby.connection_focus, ConnectionFocus::Back);
    assert_eq!(
        lobby.handle_key(LobbyKey::Confirm, &state, &[]),
        LobbyAction::Back
    );
    assert_eq!(
        lobby.handle_key(LobbyKey::Back, &state, &[]),
        LobbyAction::Back
    );
}

#[test]
fn test_list_page_keys() {
    let mut lobby = Lobby::new();
    let state = open_state();
    assert_eq!(lobby.list_focus, ListFocus::Create);
    assert_eq!(
        lobby.handle_key(LobbyKey::Up, &state, &state.rooms),
        LobbyAction::None
    );
    assert_eq!(lobby.list_focus, ListFocus::Room(2));
    assert_eq!(
        lobby.handle_key(LobbyKey::Confirm, &state, &state.rooms),
        LobbyAction::None
    );
    assert_eq!(
        lobby.handle_key(LobbyKey::Up, &state, &state.rooms),
        LobbyAction::None
    );
    assert_eq!(lobby.list_focus, ListFocus::Room(1));
    assert_eq!(
        lobby.handle_key(LobbyKey::Confirm, &state, &state.rooms),
        LobbyAction::Join(1)
    );
    assert_eq!(
        lobby.handle_key(LobbyKey::Down, &state, &state.rooms),
        LobbyAction::None
    );
    assert_eq!(
        lobby.handle_key(LobbyKey::Down, &state, &state.rooms),
        LobbyAction::None
    );
    assert_eq!(lobby.list_focus, ListFocus::Create);
    assert_eq!(
        lobby.handle_key(LobbyKey::Confirm, &state, &state.rooms),
        LobbyAction::Navigate(LobbyPage::Create)
    );
}

#[test]
fn test_create_page_name_editing_and_actions() {
    let mut lobby = Lobby::new();
    lobby.page = LobbyPage::Create;
    let stages = vec![String::from("1"), String::from("2")];
    assert_eq!(lobby.create.focus, CreateFocus::Create);
    assert_eq!(
        lobby.handle_create_key(LobbyKey::Up, &stages),
        LobbyAction::None
    );
    assert_eq!(lobby.create.focus, CreateFocus::Stage);
    assert_eq!(
        lobby.handle_create_key(LobbyKey::Right, &stages),
        LobbyAction::None
    );
    assert_eq!(lobby.create.stage_index, 1);
    assert_eq!(
        lobby.handle_create_key(LobbyKey::Down, &stages),
        LobbyAction::None
    );
    assert_eq!(lobby.create.focus, CreateFocus::Create);
    assert_eq!(
        lobby.handle_create_key(LobbyKey::Up, &stages),
        LobbyAction::None
    );
    assert_eq!(lobby.create.focus, CreateFocus::Stage);
    assert_eq!(
        lobby.handle_create_key(LobbyKey::Up, &stages),
        LobbyAction::None
    );
    assert_eq!(lobby.create.focus, CreateFocus::Name);
    assert_eq!(
        lobby.handle_create_key(LobbyKey::Confirm, &stages),
        LobbyAction::None
    );
    assert!(lobby.create.editing);
    assert_eq!(
        lobby.handle_create_key(LobbyKey::Confirm, &stages),
        LobbyAction::None
    );
    let typed = key_event(PhysicalKey::KeyA, Key::Character("a".into()));
    assert_eq!(name_key_from_key(&typed), Some(NameKey::Char('a')));
    if let Some(name_key) = name_key_from_key(&typed) {
        lobby.create.name_key(name_key);
    }
    assert_eq!(lobby.create.name, "a");
    let backspace = key_event(
        PhysicalKey::Backspace,
        Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
    );
    assert_eq!(name_key_from_key(&backspace), Some(NameKey::Backspace));
    if let Some(name_key) = name_key_from_key(&backspace) {
        lobby.create.name_key(name_key);
    }
    assert!(lobby.create.name.is_empty());
    let enter = key_event(PhysicalKey::Enter, Key::Enter);
    assert_eq!(name_key_from_key(&enter), Some(NameKey::Enter));
    if let Some(name_key) = name_key_from_key(&enter) {
        lobby.create.name_key(name_key);
    }
    assert!(!lobby.create.editing);
    lobby.create.name = String::from("  alpha  ");
    lobby.create.focus = CreateFocus::Create;
    assert_eq!(
        lobby.handle_create_key(LobbyKey::Confirm, &stages),
        LobbyAction::Create {
            name: String::from("alpha"),
            stage: String::from("2"),
        }
    );
    assert_eq!(
        lobby.handle_create_key(LobbyKey::Back, &stages),
        LobbyAction::Navigate(LobbyPage::List)
    );
}

#[test]
fn test_room_page_keys() {
    let mut state = open_state();
    state.room = Some(RoomInfo {
        id: 1,
        name: String::from("alpha"),
        stage: String::from("1"),
        players: 2,
        playing: false,
    });
    state.role = Some(Role::Host);
    let stages = vec![String::from("1"), String::from("2")];
    let mut lobby = Lobby::new();
    lobby.page = LobbyPage::Room;
    assert_eq!(lobby.room_focus, RoomFocus::Start);
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Confirm, &state, &stages),
        LobbyAction::Start
    );
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Up, &state, &stages),
        LobbyAction::None
    );
    assert_eq!(lobby.room_focus, RoomFocus::Stage);
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Right, &state, &stages),
        LobbyAction::SetStage(String::from("2"))
    );
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Back, &state, &stages),
        LobbyAction::Leave
    );

    state.role = Some(Role::Guest);
    let mut guest = Lobby::new();
    guest.page = LobbyPage::Room;
    assert_eq!(
        guest.handle_room_key(LobbyKey::Confirm, &state, &stages),
        LobbyAction::Leave
    );
    assert_eq!(
        guest.handle_room_key(LobbyKey::Up, &state, &stages),
        LobbyAction::None
    );
}

#[test]
fn test_membership_forces_room_and_returns_to_list() {
    let mut lobby = Lobby::new();
    let mut state = open_state();
    state.room = Some(RoomInfo {
        id: 1,
        name: String::from("alpha"),
        stage: String::from("1"),
        players: 1,
        playing: false,
    });
    assert_eq!(
        lobby.membership_changed(&state),
        LobbyAction::Navigate(LobbyPage::Room)
    );
    assert_eq!(lobby.page, LobbyPage::Room);
    assert_eq!(lobby.membership_changed(&state), LobbyAction::None);
    state.room = None;
    assert_eq!(
        lobby.membership_changed(&state),
        LobbyAction::Navigate(LobbyPage::List)
    );
    assert_eq!(lobby.page, LobbyPage::List);
    assert_eq!(lobby.membership_changed(&state), LobbyAction::None);
}

#[test]
fn test_render_create_with_single_stage() {
    let stage = ParsedStage {
        name: String::from("1"),
        difficulty: 1,
        terrain: TerrainMap::new(),
        bots: Vec::new(),
    };
    let mut lobby = Lobby::new();
    lobby.create.focus = CreateFocus::Stage;
    let state = open_state();
    let atlas = SpriteAtlas::default();
    let canvas = render_lobby_canvas(LobbyScreen::Create, &lobby, &state, &[stage], &atlas, true);
    assert_ne!(canvas, baseline());
}
