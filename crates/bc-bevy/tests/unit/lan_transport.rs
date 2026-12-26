use std::net::TcpListener;
use std::time::{Duration, Instant};

use super::*;
use bc_lan::{PeerWire, RelayConfig, ServerMessage, WireMessage};

const TIMEOUT: Duration = Duration::from_secs(3);

fn local_relay() -> RelayHost {
    RelayHost::start(&RelayConfig {
        host: String::from("127.0.0.1"),
        port: 0,
        lan_urls: vec![String::from("127.0.0.1:0")],
    })
    .expect("relay binds")
}

fn wait_for_text(transport: &Transport, predicate: impl Fn(&str) -> bool) -> String {
    let deadline = Instant::now() + TIMEOUT;
    while Instant::now() < deadline {
        match transport.recv_timeout(Duration::from_millis(50)) {
            Some(TransportEvent::Text(text)) => {
                if predicate(&text) {
                    return text;
                }
            }
            Some(TransportEvent::Closed) => panic!("transport closed while waiting"),
            None => {}
        }
    }
    panic!("timed out waiting for a message");
}

fn wait_for_server(
    transport: &Transport,
    predicate: impl Fn(&ServerMessage) -> bool,
) -> ServerMessage {
    let text = wait_for_text(transport, |text| {
        ron::from_str::<ServerMessage>(text).is_ok_and(|message| predicate(&message))
    });
    ron::from_str(&text).expect("server message parses")
}

fn wait_for_peer(transport: &Transport, predicate: impl Fn(&PeerWire) -> bool) -> PeerWire {
    let text = wait_for_text(transport, |text| {
        PeerWire::parse(text).is_some_and(|peer| predicate(&peer))
    });
    PeerWire::parse(&text).expect("peer message parses")
}

#[test]
fn test_transport_handshake_and_room_round_trip() {
    let relay = local_relay();
    let address = relay.local_addr().expect("bound address").to_string();
    let transport = Transport::connect(&address);

    wait_for_server(&transport, |message| {
        matches!(message, ServerMessage::Hello { .. })
    });

    let create = WireMessage::create("alpha", "1")
        .encode()
        .expect("create encodes");
    assert!(transport.send(create));

    let room = wait_for_server(&transport, |message| {
        matches!(message, ServerMessage::Room { .. })
    });
    match room {
        ServerMessage::Room { room, role } => {
            assert_eq!(room.name, "alpha");
            assert_eq!(role, bc_lan::Role::Host);
        }
        other => panic!("unexpected message: {other:?}"),
    }
}

#[test]
fn test_transport_reports_closed_on_refused_connect() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener binds");
    let address = listener.local_addr().expect("local address").to_string();
    drop(listener);

    let transport = Transport::connect(&address);
    let deadline = Instant::now() + TIMEOUT;
    let mut closed = false;
    while Instant::now() < deadline {
        if let Some(TransportEvent::Closed) = transport.recv_timeout(Duration::from_millis(50)) {
            closed = true;
            break;
        }
    }
    assert!(closed, "refused connect reports Closed");
    assert!(!transport.is_open());
    assert!(!transport.send(String::from("late")));
}

#[test]
fn test_relay_host_binds_and_shuts_down() {
    let mut host = local_relay();
    assert!(host.local_addr().is_some());
    host.shutdown();
    assert!(host.local_addr().is_none());
    host.shutdown();
}

#[test]
fn test_transport_delivers_peer_messages() {
    let relay = local_relay();
    let address = relay.local_addr().expect("bound address").to_string();
    let host = Transport::connect(&address);
    let guest = Transport::connect(&address);

    wait_for_server(&host, |message| {
        matches!(message, ServerMessage::Hello { .. })
    });
    wait_for_server(&guest, |message| {
        matches!(message, ServerMessage::Hello { .. })
    });
    assert!(host.send(WireMessage::create("room", "1").encode().unwrap()));
    let room_id = match wait_for_server(&host, |message| {
        matches!(message, ServerMessage::Room { .. })
    }) {
        ServerMessage::Room { room, .. } => room.id,
        other => panic!("unexpected: {other:?}"),
    };
    assert!(guest.send(WireMessage::join(room_id).encode().unwrap()));
    wait_for_server(
        &host,
        |message| matches!(message, ServerMessage::Room { room, .. } if room.players == 2),
    );
    wait_for_server(
        &guest,
        |message| matches!(message, ServerMessage::Room { room, .. } if room.players == 2),
    );

    let peer = PeerWire::input(5).encode().unwrap();
    assert!(guest.send(peer));
    let forwarded = wait_for_peer(&host, |peer| peer.t == "i" && peer.b == Some(5));
    assert_eq!(forwarded.b, Some(5));
}
