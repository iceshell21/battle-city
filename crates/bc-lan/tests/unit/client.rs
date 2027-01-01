use super::*;
use crate::frame::MapFrame;
use bc_core::map::TerrainMap;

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
fn test_connection_lost_resets_without_resume() {
    let mut client = opened();
    let rooms = ServerMessage::Rooms {
        rooms: vec![room(1, false)],
    };
    client.handle_message(&text(&rooms));
    room_message(&mut client, 2, true);
    client.state.playing = true;
    client.state.notice = Some(String::from("previous"));
    let saved = LanResult {
        stage_name: String::from("1"),
        scores: vec![500],
        cleared: false,
    };
    client.state.last_result = Some(saved.clone());
    client.mirror = Some(GuestMirror::default());

    client.connection_lost();
    let state = client.state();
    assert!(!client.socket_open());
    assert!(client.mirror().is_none());
    assert_eq!(state.status, LanStatus::Closed);
    assert!(state.lan_urls.is_empty());
    assert!(state.rooms.is_empty());
    assert!(state.room.is_none());
    assert!(state.role.is_none());
    assert!(!state.playing);
    assert_eq!(state.last_result, Some(saved), "the result survives");
    assert_eq!(state.notice.as_deref(), Some("connection lost"));

    client.connection_lost();
    assert_eq!(
        client.state().notice.as_deref(),
        Some("connection lost"),
        "a close without an open socket is ignored"
    );
    assert!(
        client.create_room("a", "1").is_none(),
        "no sends after loss"
    );

    client.connect();
    assert!(client.socket_open());
    assert_eq!(client.state().status, LanStatus::Connecting);
    assert_eq!(client.state().last_result, None, "retry forgets the result");
    assert_eq!(client.state().notice, None);
    assert!(client.state().rooms.is_empty());
    assert!(client.state().lan_urls.is_empty());
    assert!(client.state().room.is_none());
}

#[test]
fn test_accepts_forged_peer_end() {
    let mut client = opened();
    room_message(&mut client, 2, false);
    assert_eq!(client.state().role, Some(Role::Host));
    client.handle_message(&text(&PeerWire::start("1")));
    assert!(
        client.mirror().is_some(),
        "a forged start from the guest is applied"
    );

    let forged = LanResult {
        stage_name: String::from("1"),
        scores: vec![999],
        cleared: false,
    };
    let end = PeerWire::end(forged.clone());
    let encoded = end.encode().expect("encode");
    assert_eq!(client.handle_message(&encoded), Some(end));
    assert!(!client.state().playing);
    assert!(client.mirror().is_none());
    assert_eq!(client.state().last_result, Some(forged));
    assert_eq!(client.state().role, Some(Role::Host), "role is not checked");

    let paused = PeerWire::paused(Some(Role::Guest));
    assert_eq!(
        client.handle_message(&paused.encode().expect("encode")),
        Some(paused)
    );
    let room_like = "(t: \"room\", room: (id: 7, name: \"x\", stage: \"1\", players: 2, playing: true), role: Guest)";
    let returned = client.handle_message(room_like).expect("peer returned");
    assert_eq!(returned.t, "room");
    assert_eq!(
        client.state().room.as_ref().map(|room| room.id),
        Some(1),
        "a room-shaped peer map does not reach server handling"
    );
    assert_eq!(client.state().role, Some(Role::Host));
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

    let frame = PeerWire::frame(FrameMessage::default());
    client.handle_message(&text(&frame));
    assert_eq!(client.mirror().map(GuestMirror::frames), Some(1));
}

#[test]
fn test_frame_payload_reaches_mirror() {
    let mut client = opened();
    client.handle_message(&text(&PeerWire::start("1")));
    let scene = SceneFrame {
        id: 1,
        time: 10.0,
        eagle_broken: false,
        map: Some(MapFrame::from_terrain(&TerrainMap::new())),
        terrain: None,
        tanks: Vec::new(),
        bullets: Vec::new(),
        explosions: Vec::new(),
        power_ups: Vec::new(),
        flickers: Vec::new(),
        score_popups: Vec::new(),
    };
    let message = FrameMessage {
        scene: Some(scene),
        view: Some(String::from("battle")),
        statistics: Some(Some(String::from("page"))),
        sounds: vec![SoundName::Pause, SoundName::BulletShot],
    };
    let wire = PeerWire::frame(message.clone());
    let encoded = wire.encode().expect("encode");
    assert!(encoded.contains("scene"));
    assert_eq!(
        PeerWire::parse(&encoded).and_then(|peer| peer.frame_message()),
        Some(message.clone())
    );
    client.handle_message(&encoded);
    let mirror = client.mirror().expect("mirror");
    assert_eq!(mirror.frames(), 1);
    let frame_mirror = mirror.frame_mirror();
    assert_eq!(frame_mirror.scene.id, 1);
    assert_eq!(frame_mirror.scene.time, 10.0);
    assert!(frame_mirror.scene.map.is_some());
    assert_eq!(frame_mirror.view.as_deref(), Some("battle"));
    assert_eq!(frame_mirror.statistics.as_deref(), Some("page"));
    assert_eq!(
        frame_mirror.sounds,
        vec![SoundName::Pause, SoundName::BulletShot]
    );

    let cleared = FrameMessage {
        statistics: Some(None),
        ..FrameMessage::default()
    };
    let clear_wire = PeerWire::frame(cleared.clone());
    let clear_text = clear_wire.encode().expect("encode");
    assert!(clear_text.contains("scene"), "a null scene keeps its key");
    assert!(clear_text.contains("statistics"));
    assert_eq!(
        PeerWire::parse(&clear_text).and_then(|peer| peer.frame_message()),
        Some(cleared)
    );
    client.handle_message(&clear_text);
    let mirror = client.mirror().expect("mirror");
    assert_eq!(mirror.frames(), 2);
    assert_eq!(mirror.frame_mirror().statistics, None);

    let mut idle = opened();
    idle.handle_message(&text(&PeerWire::frame(FrameMessage::default())));
    assert!(idle.mirror().is_none(), "frames before start are ignored");
}

#[test]
fn test_paused_wire_presence() {
    let request = PeerWire::pause(true);
    let encoded = request.encode().expect("encode");
    assert!(encoded.contains("paused"));
    assert!(!encoded.contains("by"));
    assert_eq!(PeerWire::parse(&encoded), Some(request));

    let resumed = PeerWire::paused(None);
    let encoded = resumed.encode().expect("encode");
    assert!(encoded.contains("by"), "a cleared pause still carries by");
    let parsed = PeerWire::parse(&encoded).expect("parse");
    assert_eq!(parsed.by, Some(None));
    assert_eq!(parsed.paused_by(), None);

    let paused = PeerWire::paused(Some(Role::Guest));
    let encoded = paused.encode().expect("encode");
    let parsed = PeerWire::parse(&encoded).expect("parse");
    assert_eq!(parsed.by, Some(Some(Role::Guest)));
    assert_eq!(parsed.paused_by(), Some(Role::Guest));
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
fn test_guest_builds_mirror_and_records_result() {
    let mut client = opened();
    let guest_room = RoomInfo {
        id: 7,
        name: String::from("room 7"),
        stage: String::from("3"),
        players: 2,
        playing: false,
    };
    client.handle_message(&text(&ServerMessage::Room {
        room: guest_room.clone(),
        role: Role::Guest,
    }));
    client.handle_message(&text(&PeerWire::start("3")));
    assert!(client.state().playing);
    assert!(client.mirror().is_some());

    let frame = PeerWire::frame(FrameMessage {
        scene: None,
        sounds: vec![SoundName::StageStart],
        ..FrameMessage::default()
    });
    client.handle_message(&text(&frame));
    let mirror = client.mirror().expect("mirror");
    assert_eq!(mirror.frames(), 1);
    assert_eq!(mirror.frame_mirror().sounds, vec![SoundName::StageStart]);

    let result = LanResult {
        stage_name: String::from("4"),
        scores: vec![1200, 300],
        cleared: false,
    };
    client.handle_message(&text(&PeerWire::end(result.clone())));
    assert!(!client.state().playing);
    assert_eq!(client.state().last_result, Some(result));
    assert_eq!(client.state().room, Some(guest_room));
    assert_eq!(client.state().role, Some(Role::Guest));
    assert!(client.mirror().is_none());
}

#[test]
fn test_host_stops_battle_when_guest_leaves() {
    let mut client = opened();
    room_message(&mut client, 2, false);
    client.state.playing = true;
    room_message(&mut client, 1, false);
    assert!(!client.state().playing);
    assert_eq!(client.state().notice.as_deref(), Some("Ⅱp left the battle"));
    assert_eq!(
        client.state().room.as_ref().map(|room| room.players),
        Some(1)
    );
}

#[test]
fn test_guest_resets_when_room_closes() {
    let mut client = opened();
    let guest_room = RoomInfo {
        id: 7,
        name: String::from("room 7"),
        stage: String::from("3"),
        players: 2,
        playing: false,
    };
    client.handle_message(&text(&ServerMessage::Room {
        room: guest_room,
        role: Role::Guest,
    }));
    client.handle_message(&text(&PeerWire::start("3")));
    assert!(client.mirror().is_some());

    client.handle_message(&text(&ServerMessage::RoomClosed));
    assert!(client.state().room.is_none());
    assert!(client.state().role.is_none());
    assert!(!client.state().playing);
    assert_eq!(
        client.state().notice.as_deref(),
        Some("Ⅰp left, room closed")
    );
    assert!(client.mirror().is_none());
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
