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
