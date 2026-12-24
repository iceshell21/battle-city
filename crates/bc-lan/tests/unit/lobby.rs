use super::*;

fn room(id: u32, players: u8, playing: bool) -> RoomInfo {
    RoomInfo {
        id,
        name: format!("room-{id}"),
        stage: String::from("1"),
        players,
        playing,
    }
}

fn state() -> LanState {
    LanState {
        status: LanStatus::Open,
        ..LanState::default()
    }
}

#[test]
fn test_render_priority() {
    let lobby = Lobby::new();
    let mut closed = LanState::default();
    assert_eq!(lobby.screen(&closed), Some(LobbyScreen::Connection));
    let open = state();
    assert_eq!(lobby.screen(&open), Some(LobbyScreen::List));

    let mut create = Lobby::new();
    create.page = LobbyPage::Create;
    assert_eq!(create.screen(&open), Some(LobbyScreen::Create));
    closed.status = LanStatus::Connecting;
    assert_eq!(
        create.screen(&closed),
        Some(LobbyScreen::Connection),
        "connection outranks create"
    );

    let mut room_page = Lobby::new();
    room_page.page = LobbyPage::Room;
    assert_eq!(room_page.screen(&open), None);
    let mut with_room = state();
    with_room.room = Some(room(1, 1, false));
    assert_eq!(room_page.screen(&with_room), Some(LobbyScreen::Room));

    let mut host = with_room.clone();
    host.playing = true;
    host.role = Some(Role::Host);
    assert_eq!(lobby.screen(&host), Some(LobbyScreen::HostBattle));
    let mut guest = state();
    guest.playing = true;
    guest.role = Some(Role::Guest);
    assert_eq!(lobby.screen(&guest), Some(LobbyScreen::GuestBattle));
}

#[test]
fn test_membership_navigation() {
    let mut lobby = Lobby::new();
    let mut with_room = state();
    with_room.room = Some(room(1, 1, false));
    assert_eq!(
        lobby.membership_changed(&with_room),
        LobbyAction::Navigate(LobbyPage::Room)
    );
    assert_eq!(lobby.page, LobbyPage::Room);
    assert_eq!(lobby.membership_changed(&with_room), LobbyAction::None);
    let without = state();
    assert_eq!(
        lobby.membership_changed(&without),
        LobbyAction::Navigate(LobbyPage::List)
    );
    assert_eq!(lobby.page, LobbyPage::List);
    assert_eq!(
        lobby.page_changed(LobbyPage::List, &with_room),
        LobbyAction::Leave
    );
    assert_eq!(
        lobby.page_changed(LobbyPage::Room, &with_room),
        LobbyAction::None
    );
}

#[test]
fn test_connection_keys() {
    let mut lobby = Lobby::new();
    let closed = LanState::default();
    assert_eq!(lobby.connection_focus, ConnectionFocus::Retry);
    assert_eq!(
        lobby.handle_key(LobbyKey::Confirm, &closed, &[]),
        LobbyAction::Connect
    );
    assert_eq!(
        lobby.handle_key(LobbyKey::Right, &closed, &[]),
        LobbyAction::None
    );
    assert_eq!(lobby.connection_focus, ConnectionFocus::Back);
    assert_eq!(
        lobby.handle_key(LobbyKey::Confirm, &closed, &[]),
        LobbyAction::Back
    );
    assert_eq!(
        lobby.handle_key(LobbyKey::Left, &closed, &[]),
        LobbyAction::None
    );
    assert_eq!(lobby.connection_focus, ConnectionFocus::Retry);
    assert_eq!(
        lobby.handle_key(LobbyKey::Back, &closed, &[]),
        LobbyAction::Back
    );
}

#[test]
fn test_room_list_keys() {
    let open = state();
    let rooms = vec![room(1, 1, false), room(2, 2, false)];
    let mut lobby = Lobby::new();
    assert_eq!(lobby.list_focus, ListFocus::Create);
    lobby.handle_key(LobbyKey::Up, &open, &rooms);
    assert_eq!(lobby.list_focus, ListFocus::Room(2));
    lobby.handle_key(LobbyKey::Up, &open, &rooms);
    assert_eq!(lobby.list_focus, ListFocus::Room(1));
    lobby.handle_key(LobbyKey::Up, &open, &rooms);
    assert_eq!(lobby.list_focus, ListFocus::Room(1), "clamped at the top");
    lobby.handle_key(LobbyKey::Down, &open, &rooms);
    lobby.handle_key(LobbyKey::Down, &open, &rooms);
    assert_eq!(lobby.list_focus, ListFocus::Create);
    lobby.handle_key(LobbyKey::Down, &open, &rooms);
    assert_eq!(lobby.list_focus, ListFocus::Back);
    lobby.handle_key(LobbyKey::Right, &open, &rooms);
    assert_eq!(lobby.list_focus, ListFocus::Create);

    lobby.list_focus = ListFocus::Room(1);
    assert_eq!(
        lobby.handle_key(LobbyKey::Confirm, &open, &rooms),
        LobbyAction::Join(1)
    );
    lobby.list_focus = ListFocus::Room(2);
    assert_eq!(
        lobby.handle_key(LobbyKey::Confirm, &open, &rooms),
        LobbyAction::None,
        "a full room is not joinable"
    );

    lobby.list_focus = ListFocus::Room(9);
    assert_eq!(
        lobby.handle_key(LobbyKey::Confirm, &open, &rooms),
        LobbyAction::Navigate(LobbyPage::Create)
    );
    assert_eq!(lobby.list_focus, ListFocus::Create, "focus falls back");

    lobby.list_focus = ListFocus::Back;
    assert_eq!(
        lobby.handle_key(LobbyKey::Confirm, &open, &rooms),
        LobbyAction::Back
    );
}

#[test]
fn test_create_keys() {
    let stages: Vec<String> = vec![String::from("1"), String::from("2"), String::from("3")];
    let mut lobby = Lobby::new();
    assert_eq!(lobby.create.focus, CreateFocus::Create);
    lobby.handle_create_key(LobbyKey::Down, &stages);
    assert_eq!(lobby.create.focus, CreateFocus::Name);
    lobby.handle_create_key(LobbyKey::Up, &stages);
    assert_eq!(lobby.create.focus, CreateFocus::Create, "rows wrap");

    lobby.create.focus = CreateFocus::Stage;
    lobby.handle_create_key(LobbyKey::Left, &stages);
    assert_eq!(lobby.create.stage_index, 0, "clamped at the first stage");
    lobby.handle_create_key(LobbyKey::Right, &stages);
    assert_eq!(lobby.create.stage_index, 1);
    lobby.handle_create_key(LobbyKey::Right, &stages);
    lobby.handle_create_key(LobbyKey::Right, &stages);
    assert_eq!(lobby.create.stage_index, 2, "clamped at the last stage");
    lobby.handle_create_key(LobbyKey::Confirm, &stages);
    assert_eq!(lobby.create.focus, CreateFocus::Create);

    lobby.handle_create_key(LobbyKey::Left, &stages);
    assert_eq!(lobby.create.focus, CreateFocus::Cancel);
    lobby.handle_create_key(LobbyKey::Right, &stages);
    assert_eq!(lobby.create.focus, CreateFocus::Create);

    lobby.create.focus = CreateFocus::Name;
    lobby.handle_create_key(LobbyKey::Confirm, &stages);
    assert!(lobby.create.editing);
    lobby.handle_create_key(LobbyKey::Down, &stages);
    assert_eq!(
        lobby.create.focus,
        CreateFocus::Name,
        "menu keys are disabled while editing"
    );
    for character in "abcdefghijklmnop".chars() {
        lobby.create.name_key(NameKey::Char(character));
    }
    assert_eq!(lobby.create.name.chars().count(), 12);
    lobby.create.name_key(NameKey::Backspace);
    assert_eq!(lobby.create.name.chars().count(), 11);
    lobby.create.name_key(NameKey::Enter);
    assert!(!lobby.create.editing);

    lobby.create.name = String::from("  my room  ");
    lobby.create.focus = CreateFocus::Create;
    assert_eq!(
        lobby.handle_create_key(LobbyKey::Confirm, &stages),
        LobbyAction::Create {
            name: String::from("my room"),
            stage: String::from("3")
        }
    );
    lobby.create.focus = CreateFocus::Cancel;
    assert_eq!(
        lobby.handle_create_key(LobbyKey::Confirm, &stages),
        LobbyAction::Navigate(LobbyPage::List)
    );
}

#[test]
fn test_room_host_keys() {
    let stages: Vec<String> = vec![String::from("1"), String::from("2")];
    let mut lobby = Lobby::new();
    let mut state = state();
    state.role = Some(Role::Host);
    state.room = Some(room(1, 1, false));
    assert_eq!(lobby.room_focus, RoomFocus::Start);
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Confirm, &state, &stages),
        LobbyAction::None,
        "one player cannot start"
    );
    state.room.as_mut().expect("room").players = 2;
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Confirm, &state, &stages),
        LobbyAction::Start
    );
    lobby.handle_room_key(LobbyKey::Down, &state, &stages);
    assert_eq!(lobby.room_focus, RoomFocus::Leave);
    lobby.handle_room_key(LobbyKey::Down, &state, &stages);
    assert_eq!(lobby.room_focus, RoomFocus::Stage);
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Right, &state, &stages),
        LobbyAction::SetStage(String::from("2"))
    );
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Left, &state, &stages),
        LobbyAction::SetStage(String::from("1"))
    );
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Back, &state, &stages),
        LobbyAction::Leave
    );
    state.room = None;
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Confirm, &state, &stages),
        LobbyAction::Navigate(LobbyPage::List)
    );
}

#[test]
fn test_room_guest_keys() {
    let stages = vec![String::from("1")];
    let mut lobby = Lobby::new();
    let mut state = state();
    state.role = Some(Role::Guest);
    state.room = Some(room(1, 2, false));
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Confirm, &state, &stages),
        LobbyAction::Leave
    );
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Up, &state, &stages),
        LobbyAction::None
    );
    assert_eq!(
        lobby.handle_room_key(LobbyKey::Back, &state, &stages),
        LobbyAction::Leave
    );
}

#[test]
fn test_seats_and_status() {
    let mut state = state();
    state.role = Some(Role::Host);
    state.room = Some(room(1, 1, false));
    let rows = seats(&state);
    assert_eq!(rows[0].label, "Ⅰp");
    assert!(rows[0].own);
    assert!(!rows[1].ready);
    assert_eq!(room_status(&state), "waiting for Ⅱp to join");
    state.room.as_mut().expect("room").players = 2;
    assert!(seats(&state)[1].ready);
    assert_eq!(room_status(&state), "press fire to start");
    state.role = Some(Role::Guest);
    assert!(seats(&state)[1].own);
    assert_eq!(room_status(&state), "waiting for Ⅰp to start");
}

#[test]
fn test_result_line() {
    let result = LanResult {
        stage_name: String::from("3"),
        scores: vec![12300, 450],
        cleared: false,
    };
    assert_eq!(
        result_line(&result),
        "last: game over at stage 3  Ⅰp-12300  Ⅱp-450"
    );
    let cleared = LanResult {
        stage_name: String::from("35"),
        scores: vec![0],
        cleared: true,
    };
    assert_eq!(result_line(&cleared), "last: all cleared  Ⅰp-00");
}
