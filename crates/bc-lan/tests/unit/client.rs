use super::*;

fn text<T: serde::Serialize>(value: &T) -> String {
    ron::ser::to_string(value).expect("encode")
}

fn room(players: u8, playing: bool) -> RoomInfo {
    RoomInfo {
        id: 1,
        name: String::from("room"),
        stage: String::from("1"),
        players,
        playing,
    }
}

fn opened() -> LanClient {
    let mut client = LanClient::new();
    client.connect();
    let hello = ServerMessage::Hello {
        lan_urls: vec![String::from("127.0.0.1:8080")],
    };
    client.handle_message(&text(&hello));
    client
}

fn room_message(client: &mut LanClient, players: u8, playing: bool) {
    let message = ServerMessage::Room {
        room: room(players, playing),
        role: Role::Host,
    };
    client.handle_message(&text(&message));
}

#[test]
fn test_initial_state() {
    let client = LanClient::new();
    assert_eq!(*client.state(), LanState::default());
    assert_eq!(client.state().status, LanStatus::Closed);
    assert!(!client.socket_open());
    assert!(client.mirror().is_none());
}

#[test]
fn test_connect_lifecycle() {
    let mut client = LanClient::new();
    client.connect();
    assert!(client.socket_open());
    assert_eq!(client.state().status, LanStatus::Connecting);
    client.connect();
    assert_eq!(client.state().status, LanStatus::Connecting);

    let hello = ServerMessage::Hello {
        lan_urls: vec![String::from("127.0.0.1:8080")],
    };
    client.handle_message(&text(&hello));
    assert_eq!(client.state().status, LanStatus::Open);
    assert_eq!(
        client.state().lan_urls,
        vec![String::from("127.0.0.1:8080")]
    );

    client.state.last_result = Some(LanResult {
        stage_name: String::from("1"),
        scores: vec![100],
        cleared: false,
    });
    client.connection_lost();
    assert!(!client.socket_open());
    assert_eq!(client.state().status, LanStatus::Closed);
    assert_eq!(client.state().notice.as_deref(), Some("connection lost"));
    assert!(client.state().last_result.is_some(), "the result survives");

    client.connect();
    client.disconnect();
    assert_eq!(*client.state(), LanState::default());
}

#[test]
fn test_send_guard() {
    let mut client = LanClient::new();
    assert_eq!(client.create_room("a", "1"), None);
    client.connect();
    assert!(client.create_room("a", "1").is_some());
    client.disconnect();
    assert_eq!(client.create_room("a", "1"), None);
}

#[test]
fn test_room_partner_notices() {
    let mut client = opened();
    room_message(&mut client, 1, false);
    assert_eq!(
        client.state().room.as_ref().map(|room| room.players),
        Some(1)
    );
    assert_eq!(client.state().role, Some(Role::Host));

    room_message(&mut client, 2, false);
    assert_eq!(client.state().notice, None, "a partner joined");

    client.state.playing = true;
    room_message(&mut client, 1, false);
    assert_eq!(client.state().notice.as_deref(), Some("Ⅱp left the battle"));
    assert!(!client.state().playing);

    room_message(&mut client, 1, true);
    assert_eq!(
        client.state().notice.as_deref(),
        Some("Ⅱp left the battle"),
        "unrelated updates keep the notice"
    );

    client.state.notice = Some(String::from("Ⅱp left"));
    let other = ServerMessage::Room {
        room: RoomInfo {
            id: 2,
            ..room(2, false)
        },
        role: Role::Host,
    };
    client.handle_message(&text(&other));
    assert_eq!(client.state().notice, None, "another room clears it");
}

#[test]
fn test_room_closed_resets() {
    let mut client = opened();
    room_message(&mut client, 2, true);
    client.state.playing = true;
    client.mirror = Some(GuestMirror::default());
    client.state.last_result = Some(LanResult {
        stage_name: String::from("2"),
        scores: vec![],
        cleared: false,
    });
    client.handle_message(&text(&ServerMessage::RoomClosed));
    assert!(client.state().room.is_none());
    assert!(client.state().role.is_none());
    assert!(!client.state().playing);
    assert!(client.mirror().is_none());
    assert!(client.state().last_result.is_some(), "the result survives");
    assert_eq!(
        client.state().notice.as_deref(),
        Some("Ⅰp left, room closed")
    );
}

#[test]
fn test_start_creates_mirror() {
    let mut client = opened();
    let start = PeerWire::start("2");
    assert_eq!(client.handle_message(&text(&start)), Some(start.clone()));
    assert!(client.state().playing);
    assert!(client.state().notice.is_none());
    assert!(client.state().last_result.is_none());
    assert_eq!(client.mirror().map(GuestMirror::frames), Some(0));

    let frame = PeerWire {
        t: String::from("f"),
        ..PeerWire::default()
    };
    client.handle_message(&text(&frame));
    assert_eq!(client.mirror().map(GuestMirror::frames), Some(1));
}

#[test]
fn test_end_clears_mirror() {
    let mut client = opened();
    client.handle_message(&text(&PeerWire::start("2")));
    let result = LanResult {
        stage_name: String::from("2"),
        scores: vec![100, 50],
        cleared: false,
    };
    client.handle_message(&text(&PeerWire::end(result.clone())));
    assert!(client.mirror().is_none());
    assert!(!client.state().playing);
    assert_eq!(client.state().last_result, Some(result));
}

#[test]
fn test_peer_routing() {
    let mut client = opened();
    let input = PeerWire {
        t: String::from("i"),
        b: Some(5),
        ..PeerWire::default()
    };
    assert_eq!(client.handle_message(&text(&input)), Some(input));
    assert_eq!(client.handle_message("not ron"), None);
    assert_eq!(
        client.handle_message(&text(&ServerMessage::Rooms { rooms: vec![] })),
        None
    );
}

#[test]
fn test_leave_room() {
    let mut client = opened();
    assert_eq!(client.leave_room(), None);
    room_message(&mut client, 2, false);
    client.mirror = Some(GuestMirror::default());
    client.state.playing = true;
    client.state.last_result = Some(LanResult {
        stage_name: String::from("1"),
        scores: vec![],
        cleared: true,
    });
    client.state.notice = Some(String::from("keep me"));
    let sent = client.leave_room().expect("leave sent");
    assert_eq!(
        WireMessage::parse(&sent).map(|message| message.t),
        Some(String::from("leave"))
    );
    assert!(client.state().room.is_none());
    assert!(client.state().role.is_none());
    assert!(!client.state().playing);
    assert!(client.state().last_result.is_none());
    assert_eq!(client.state().notice.as_deref(), Some("keep me"));
    assert!(client.mirror().is_none());
}

#[test]
fn test_start_game_order() {
    let mut client = opened();
    room_message(&mut client, 2, false);
    client.state.role = Some(Role::Guest);
    assert!(client.start_game().is_empty());

    client.state.role = Some(Role::Host);
    let sent = client.start_game();
    assert_eq!(sent.len(), 2);
    let start = PeerWire::parse(&sent[0]).expect("start");
    assert_eq!(start.t, "start");
    assert_eq!(start.stage.as_deref(), Some("1"));
    let playing = WireMessage::parse(&sent[1]).expect("playing");
    assert_eq!(playing.t, "playing");
    assert_eq!(playing.playing, Some(true));
    assert!(client.state().playing);

    room_message(&mut client, 2, true);
    assert!(
        client.start_game().is_empty(),
        "the relay marked the room as playing"
    );
}

#[test]
fn test_finish_game() {
    let mut client = opened();
    room_message(&mut client, 2, false);
    client.start_game();
    let result = LanResult {
        stage_name: String::from("1"),
        scores: vec![300],
        cleared: false,
    };
    let sent = client.finish_game(result.clone());
    assert_eq!(sent.len(), 2);
    assert_eq!(
        PeerWire::parse(&sent[0]).and_then(|peer| peer.result),
        Some(result.clone())
    );
    assert_eq!(
        WireMessage::parse(&sent[1]).and_then(|message| message.playing),
        Some(false)
    );
    assert!(!client.state().playing);
    assert_eq!(client.state().last_result, Some(result));
}
