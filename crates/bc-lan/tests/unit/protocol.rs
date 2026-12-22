use super::*;

fn room_info() -> RoomInfo {
    RoomInfo {
        id: 3,
        name: String::from("room"),
        stage: String::from("2"),
        players: 2,
        playing: true,
    }
}

#[test]
fn test_room_status() {
    let mut room = room_info();
    room.players = 1;
    room.playing = false;
    assert!(room.joinable());
    assert_eq!(room.status(), RoomStatus::Waiting);
    room.players = 2;
    assert!(!room.joinable());
    assert_eq!(room.status(), RoomStatus::Full);
    room.playing = true;
    assert_eq!(room.status(), RoomStatus::Playing);
}

#[test]
fn test_server_message_round_trip() {
    let messages = vec![
        ServerMessage::Hello {
            lan_urls: vec![String::from("192.168.0.5:8080")],
        },
        ServerMessage::Rooms {
            rooms: vec![room_info()],
        },
        ServerMessage::Room {
            room: room_info(),
            role: Role::Guest,
        },
        ServerMessage::RoomClosed,
        ServerMessage::Error {
            message: String::from("room is gone"),
        },
        ServerMessage::Info { rooms: 3 },
    ];
    for message in messages {
        let text = message.encode().expect("encode");
        assert_eq!(
            ron::from_str::<ServerMessage>(&text).expect("decode"),
            message
        );
    }
}

#[test]
fn test_wire_message_round_trip() {
    for message in [
        WireMessage::create("room", "5"),
        WireMessage::join(2),
        WireMessage::leave(),
        WireMessage::stage("7"),
        WireMessage::playing(true),
        WireMessage::info(),
    ] {
        let text = message.encode().expect("encode");
        assert_eq!(WireMessage::parse(&text), Some(message));
    }
}

#[test]
fn test_control_and_info_classification() {
    for t in CONTROL_TYPES {
        let message = WireMessage {
            t: String::from(t),
            ..WireMessage::default()
        };
        assert!(message.is_control(), "{t}");
        assert!(!message.is_info(), "{t}");
    }
    assert!(WireMessage::info().is_info());
    assert!(!WireMessage::info().is_control());
}

#[test]
fn test_tag_of_peer_payload() {
    let tag = MessageTag::parse("(t: \"start\", stage: \"2\")").expect("tag");
    assert_eq!(tag.t, "start");
    let tag = MessageTag::parse("(stage: \"2\")").expect("tag");
    assert_eq!(tag.t, "");
    assert!(MessageTag::parse("not ron").is_none());
}

#[test]
fn test_tag_ignores_unknown_fields() {
    let tag =
        MessageTag::parse("(t: \"f\", scene: (tanks: [], time: 1.5), view: None)").expect("tag");
    assert_eq!(tag.t, "f");
}
