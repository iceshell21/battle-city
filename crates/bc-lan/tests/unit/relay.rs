use std::net::Ipv4Addr;

use super::*;
use crate::wire::{read_frame, write_frame};

const HOST: ClientId = ClientId(1);
const GUEST: ClientId = ClientId(2);
const LOBBY: ClientId = ClientId(3);

fn relay() -> Relay {
    Relay::new(vec![String::from("192.168.0.5:8080")])
}

fn server(text: &str) -> ServerMessage {
    ron::from_str(text).expect("server message")
}

fn messages(out: &[Outgoing], to: ClientId) -> Vec<ServerMessage> {
    out.iter()
        .filter(|message| message.to == to)
        .map(|message| server(&message.text))
        .collect()
}

fn create(relay: &mut Relay, client: ClientId, name: &str, stage: &str) -> Vec<Outgoing> {
    let text = WireMessage::create(name, stage).encode().expect("encode");
    relay.handle(client, &text)
}

fn join(relay: &mut Relay, client: ClientId, room_id: u32) -> Vec<Outgoing> {
    let text = WireMessage::join(room_id).encode().expect("encode");
    relay.handle(client, &text)
}

fn leave(relay: &mut Relay, client: ClientId) -> Vec<Outgoing> {
    let text = WireMessage::leave().encode().expect("encode");
    relay.handle(client, &text)
}

fn two_players() -> Relay {
    let mut relay = relay();
    relay.connect(HOST);
    relay.connect(GUEST);
    create(&mut relay, HOST, "duo", "1");
    join(&mut relay, GUEST, 1);
    relay
}

#[test]
fn test_connect_greets_with_hello_then_rooms() {
    let mut relay = relay();
    let out = relay.connect(HOST);
    assert_eq!(out.len(), 2);
    assert_eq!(
        server(&out[0].text),
        ServerMessage::Hello {
            lan_urls: vec![String::from("192.168.0.5:8080")]
        }
    );
    assert_eq!(
        server(&out[1].text),
        ServerMessage::Rooms { rooms: Vec::new() }
    );
}

#[test]
fn test_create_room_defaults() {
    let mut relay = relay();
    relay.connect(HOST);
    let text = WireMessage {
        t: String::from("create"),
        ..WireMessage::default()
    }
    .encode()
    .expect("encode");
    let out = relay.handle(HOST, &text);
    let host = messages(&out, HOST);
    assert_eq!(host.len(), 1, "the host is in the room, so it gets no list");
    assert!(matches!(
        &host[0],
        ServerMessage::Room { room, role } if room.id == 1 && room.name == "room 1" && room.stage == "1" && *role == Role::Host
    ));
}

#[test]
fn test_create_truncates_name() {
    let mut relay = relay();
    relay.connect(HOST);
    let out = create(&mut relay, HOST, "  abcdefghijklmnop  ", "5");
    let host = messages(&out, HOST);
    assert!(matches!(
        &host[0],
        ServerMessage::Room { room, .. } if room.name == "abcdefghijkl" && room.stage == "5"
    ));
}

#[test]
fn test_room_ids_are_monotonic() {
    let mut relay = relay();
    relay.connect(HOST);
    relay.connect(GUEST);
    relay.connect(LOBBY);
    create(&mut relay, HOST, "a", "1");
    join(&mut relay, GUEST, 1);
    leave(&mut relay, HOST);
    assert_eq!(relay.room_count(), 0);
    let out = create(&mut relay, LOBBY, "b", "1");
    let lobby = messages(&out, LOBBY);
    assert!(matches!(
        &lobby[0],
        ServerMessage::Room { room, .. } if room.id == 2
    ));
}

#[test]
fn test_room_cap() {
    let mut relay = relay();
    for index in 0..MAX_ROOMS as u64 {
        let client = ClientId(100 + index);
        relay.connect(client);
        create(&mut relay, client, "r", "1");
    }
    assert_eq!(relay.room_count(), MAX_ROOMS);
    relay.connect(LOBBY);
    let out = create(&mut relay, LOBBY, "overflow", "1");
    assert_eq!(
        messages(&out, LOBBY),
        vec![ServerMessage::Error {
            message: String::from("too many rooms")
        }]
    );
    assert_eq!(relay.room_count(), MAX_ROOMS);
}

#[test]
fn test_join_validation() {
    let mut relay = relay();
    relay.connect(HOST);
    relay.connect(GUEST);
    let out = join(&mut relay, GUEST, 99);
    assert_eq!(
        messages(&out, GUEST),
        vec![
            ServerMessage::Error {
                message: String::from("room is gone")
            },
            ServerMessage::Rooms { rooms: Vec::new() },
        ]
    );

    create(&mut relay, HOST, "a", "1");
    join(&mut relay, GUEST, 1);
    relay.connect(LOBBY);
    let out = join(&mut relay, LOBBY, 1);
    assert_eq!(
        messages(&out, LOBBY),
        vec![ServerMessage::Error {
            message: String::from("room is full")
        }]
    );

    let out = join(&mut relay, HOST, 1);
    assert_eq!(
        messages(&out, HOST),
        vec![ServerMessage::Error {
            message: String::from("room is full")
        }]
    );
}

#[test]
fn test_failed_join_preserves_current_room() {
    let mut relay = relay();
    relay.connect(HOST);
    relay.connect(GUEST);
    relay.connect(LOBBY);
    create(&mut relay, HOST, "a", "1");
    join(&mut relay, GUEST, 1);
    create(&mut relay, LOBBY, "mine", "4");
    join(&mut relay, LOBBY, 1);
    let out = relay.handle(LOBBY, &WireMessage::stage("9").encode().expect("encode"));
    assert!(out.iter().any(|message| message.to == LOBBY
        && matches!(server(&message.text), ServerMessage::Room { room, .. } if room.stage == "9")));
}

#[test]
fn test_join_announces_both_seats() {
    let mut relay = relay();
    relay.connect(HOST);
    relay.connect(GUEST);
    relay.connect(LOBBY);
    create(&mut relay, HOST, "a", "1");
    let out = join(&mut relay, GUEST, 1);
    assert!(matches!(
        messages(&out, HOST).as_slice(),
        [ServerMessage::Room { room, role: Role::Host }] if room.players == 2
    ));
    assert!(matches!(
        messages(&out, GUEST).as_slice(),
        [ServerMessage::Room { room, role: Role::Guest }] if room.players == 2
    ));
    assert!(matches!(
        messages(&out, LOBBY).as_slice(),
        [ServerMessage::Rooms { rooms }] if rooms.len() == 1 && rooms[0].players == 2
    ));
}

#[test]
fn test_guest_leave_keeps_room() {
    let mut relay = two_players();
    let playing = WireMessage::playing(true).encode().expect("encode");
    relay.handle(HOST, &playing);
    let out = leave(&mut relay, GUEST);
    assert_eq!(relay.room_count(), 1);
    let host = messages(&out, HOST);
    assert!(matches!(
        &host[0],
        ServerMessage::Room { room, role: Role::Host } if room.players == 1 && !room.playing
    ));
    assert!(messages(&out, GUEST)
        .iter()
        .any(|message| matches!(message, ServerMessage::Rooms { .. })));
}

#[test]
fn test_host_leave_dissolves_room() {
    let mut relay = two_players();
    let out = leave(&mut relay, HOST);
    assert_eq!(relay.room_count(), 0);
    let guest = messages(&out, GUEST);
    assert_eq!(guest[0], ServerMessage::RoomClosed);
    assert!(guest
        .iter()
        .skip(1)
        .any(|message| matches!(message, ServerMessage::Rooms { .. })));
    let host = messages(&out, HOST);
    assert!(host
        .iter()
        .any(|message| matches!(message, ServerMessage::Rooms { .. })));
}

#[test]
fn test_disconnect_mirrors_leave_without_reply() {
    let mut relay = two_players();
    let out = relay.disconnect(GUEST);
    assert_eq!(relay.room_count(), 1);
    assert!(
        messages(&out, GUEST).is_empty(),
        "no messages to a gone client"
    );
    assert!(matches!(
        messages(&out, HOST).as_slice(),
        [ServerMessage::Room { room, .. }] if room.players == 1
    ));
    relay.connect(GUEST);
    join(&mut relay, GUEST, 1);
    let out = relay.disconnect(HOST);
    assert_eq!(relay.room_count(), 0);
    assert_eq!(messages(&out, GUEST)[0], ServerMessage::RoomClosed);
}

#[test]
fn test_host_only_controls() {
    let mut relay = two_players();
    let guest_stage = relay.handle(GUEST, &WireMessage::stage("9").encode().expect("encode"));
    assert!(guest_stage.is_empty());

    let text = WireMessage::stage("3").encode().expect("encode");
    let out = relay.handle(HOST, &text);
    assert!(messages(&out, HOST)
        .iter()
        .any(|message| matches!(message, ServerMessage::Room { room, .. } if room.stage == "3")));

    let playing = WireMessage::playing(true).encode().expect("encode");
    let out = relay.handle(HOST, &playing);
    assert!(matches!(
        messages(&out, HOST).as_slice(),
        [ServerMessage::Room { room, .. }] if room.playing
    ));
    let out = relay.handle(HOST, &playing);
    assert!(
        !out.is_empty(),
        "the room is re-announced even when the value does not change"
    );

    let out = relay.handle(HOST, &WireMessage::stage("4").encode().expect("encode"));
    assert!(
        messages(&out, HOST).iter().all(
            |message| !matches!(message, ServerMessage::Room { room, .. } if room.stage == "4")
        ),
        "stage changes are ignored while playing"
    );
}

#[test]
fn test_playing_without_guest_stores_false() {
    let mut relay = relay();
    relay.connect(HOST);
    create(&mut relay, HOST, "a", "1");
    let playing = WireMessage::playing(true).encode().expect("encode");
    let out = relay.handle(HOST, &playing);
    assert!(matches!(
        messages(&out, HOST).as_slice(),
        [ServerMessage::Room { room, .. }] if !room.playing
    ));
}

#[test]
fn test_forwards_peer_messages_verbatim() {
    let mut relay = two_players();
    let text = String::from("(t: \"start\", stage: \"2\")");
    let out = relay.handle(HOST, &text);
    assert_eq!(
        out,
        vec![Outgoing {
            to: GUEST,
            text: text.clone()
        }]
    );
    let out = relay.handle(GUEST, "(t: \"i\", b: 5)");
    assert_eq!(out[0].to, HOST);
    let out = relay.handle(GUEST, "(stage: \"2\")");
    assert_eq!(out[0].to, HOST, "untagged payloads are forwarded");
    assert!(relay.handle(GUEST, "not ron").is_empty());

    relay.connect(LOBBY);
    assert!(
        relay.handle(LOBBY, &text).is_empty(),
        "lobby members forward nothing"
    );
}

#[test]
fn test_info_probe_reports_rooms() {
    let mut relay = relay();
    relay.connect(HOST);
    create(&mut relay, HOST, "a", "1");
    let out = relay.handle(HOST, &WireMessage::info().encode().expect("encode"));
    assert_eq!(messages(&out, HOST), vec![ServerMessage::Info { rooms: 1 }]);
}

#[test]
fn test_ranks_lan_addresses() {
    let addresses = [
        Ipv4Addr::new(100, 64, 0, 1),
        Ipv4Addr::new(172, 20, 0, 1),
        Ipv4Addr::new(10, 0, 0, 1),
        Ipv4Addr::new(192, 168, 1, 1),
        Ipv4Addr::new(8, 8, 8, 8),
        Ipv4Addr::new(10, 0, 0, 2),
    ];
    assert_eq!(
        lan_addresses(&addresses),
        vec![
            Ipv4Addr::new(192, 168, 1, 1),
            Ipv4Addr::new(10, 0, 0, 1),
            Ipv4Addr::new(10, 0, 0, 2),
            Ipv4Addr::new(172, 20, 0, 1),
            Ipv4Addr::new(100, 64, 0, 1),
            Ipv4Addr::new(8, 8, 8, 8),
        ]
    );
    assert_eq!(rank_address(Ipv4Addr::new(192, 168, 0, 1)), 0);
    assert_eq!(rank_address(Ipv4Addr::new(10, 1, 2, 3)), 1);
    assert_eq!(rank_address(Ipv4Addr::new(172, 31, 0, 1)), 2);
    assert_eq!(rank_address(Ipv4Addr::new(172, 32, 0, 1)), 3);
}

#[test]
fn test_share_address() {
    assert_eq!(
        share_address(Ipv4Addr::new(192, 168, 1, 7), 8080),
        "192.168.1.7:8080"
    );
}

#[test]
fn test_relay_service_round_trip() {
    let mut relay = LanRelay::bind(&RelayConfig {
        host: String::from("127.0.0.1"),
        port: 0,
        lan_urls: vec![String::from("127.0.0.1:8080")],
    })
    .expect("bind");
    let mut client = TcpStream::connect(relay.local_addr()).expect("connect");
    let hello = read_frame(&mut client).expect("read").expect("hello");
    assert!(hello.contains("Hello"), "{hello}");
    let rooms = read_frame(&mut client).expect("read").expect("rooms");
    assert!(rooms.contains("Rooms"), "{rooms}");

    let create = WireMessage::create("socket", "2").encode().expect("encode");
    write_frame(&mut client, &create).expect("write");
    let room = read_frame(&mut client).expect("read").expect("room");
    assert!(room.contains("socket"), "{room}");

    relay.shutdown();
    loop {
        match read_frame(&mut client) {
            Ok(Some(_)) => continue,
            Ok(None) => break,
            Err(_) => break,
        }
    }
}
