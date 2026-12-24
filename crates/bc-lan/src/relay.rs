//! Room registry of the relay and the TCP service around it.
//!
//! The registry is pure: [`Relay::handle`] turns one received text message
//! into a list of [`Outgoing`] messages. The service ([`LanRelay`]) runs the
//! registry on its own thread, reads frames from each connection and writes
//! the outgoing frames back.

use std::collections::BTreeMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::protocol::{MessageTag, Role, RoomInfo, ServerMessage, WireMessage};
use crate::wire::{read_frame, write_frame, FrameError};

/// Maximum number of simultaneous rooms.
pub const MAX_ROOMS: usize = 32;
/// Maximum room-name length in UTF-16 code units.
pub const MAX_NAME_LENGTH: usize = 12;
/// First port tried by the service in host mode.
pub const FIRST_PORT: u16 = 8080;

/// Rank of a LAN address: common home ranges first, VPN ranges last.
pub fn rank_address(ip: Ipv4Addr) -> u8 {
    let octets = ip.octets();
    if octets[0] == 192 && octets[1] == 168 {
        0
    } else if octets[0] == 10 {
        1
    } else if octets[0] == 172 && (16..=31).contains(&octets[1]) {
        2
    } else {
        3
    }
}

/// Sorts addresses by rank, keeping enumeration order inside a rank.
pub fn lan_addresses(addresses: &[Ipv4Addr]) -> Vec<Ipv4Addr> {
    let mut sorted = addresses.to_vec();
    sorted.sort_by_key(|ip| rank_address(*ip));
    sorted
}

/// Address other machines can use to reach the relay.
pub fn share_address(ip: Ipv4Addr, port: u16) -> String {
    format!("{ip}:{port}")
}

/// Identity of one connected client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClientId(pub u64);

/// One message to deliver to a client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    /// Recipient.
    pub to: ClientId,
    /// Encoded RON text.
    pub text: String,
}

/// One room: a host, at most one guest and the lobby-visible state.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Room {
    id: u32,
    name: String,
    stage: String,
    playing: bool,
    host: ClientId,
    guest: Option<ClientId>,
}

impl Room {
    /// Lobby snapshot of the room.
    fn info(&self) -> RoomInfo {
        RoomInfo {
            id: self.id,
            name: self.name.clone(),
            stage: self.stage.clone(),
            players: if self.guest.is_some() { 2 } else { 1 },
            playing: self.playing,
        }
    }
}

/// Room registry of the relay, independent of the transport.
#[derive(Debug)]
pub struct Relay {
    rooms: Vec<Room>,
    next_room_id: u32,
    members: BTreeMap<ClientId, Option<u32>>,
    lan_urls: Vec<String>,
}

impl Relay {
    /// Creates an empty registry announcing the given lobby addresses.
    pub fn new(lan_urls: Vec<String>) -> Self {
        Self {
            rooms: Vec::new(),
            next_room_id: 1,
            members: BTreeMap::new(),
            lan_urls,
        }
    }

    /// Number of open rooms.
    pub fn room_count(&self) -> usize {
        self.rooms.len()
    }

    /// Snapshot of every room in creation order.
    pub fn room_list(&self) -> Vec<RoomInfo> {
        self.rooms.iter().map(Room::info).collect()
    }

    /// Registers a connection and greets it with `hello` and the room list.
    pub fn connect(&mut self, client: ClientId) -> Vec<Outgoing> {
        self.members.insert(client, None);
        let mut out = Vec::new();
        self.send(
            &mut out,
            client,
            &ServerMessage::Hello {
                lan_urls: self.lan_urls.clone(),
            },
        );
        self.send(
            &mut out,
            client,
            &ServerMessage::Rooms {
                rooms: self.room_list(),
            },
        );
        out
    }

    /// Handles a closed connection.
    ///
    /// It applies the same leave semantics as an explicit leave (a host
    /// dissolves the room and notifies the guest, a guest frees the seat),
    /// removes the connection and keeps no resume state: reconnecting creates
    /// a brand-new identity with no memory of the previous room.
    pub fn disconnect(&mut self, client: ClientId) -> Vec<Outgoing> {
        let mut out = Vec::new();
        self.leave(client, &mut out);
        self.members.remove(&client);
        out.retain(|message| message.to != client);
        out
    }

    /// Handles one text message of a client.
    ///
    /// Malformed messages are dropped silently. The `info` probe answers the
    /// room count to the requester only, and control types are handled by the
    /// registry. Anything else is forwarded verbatim to the room peer with no
    /// sender authentication or direction check, preserving the reference
    /// relay's blind-trust policy.
    pub fn handle(&mut self, client: ClientId, text: &str) -> Vec<Outgoing> {
        let Some(tag) = MessageTag::parse(text) else {
            tracing::debug!(?client, "malformed message dropped");
            return Vec::new();
        };
        let mut out = Vec::new();
        if tag.t == crate::protocol::INFO_TYPE {
            self.send(
                &mut out,
                client,
                &ServerMessage::Info {
                    rooms: self.rooms.len() as u32,
                },
            );
            return out;
        }
        if !crate::protocol::CONTROL_TYPES.contains(&tag.t.as_str()) {
            self.forward(client, text, &mut out);
            return out;
        }
        let Some(message) = WireMessage::parse(text) else {
            tracing::debug!(?client, kind = %tag.t, "control message dropped");
            return Vec::new();
        };
        match tag.t.as_str() {
            "create" => self.on_create(client, &message, &mut out),
            "join" => self.on_join(client, &message, &mut out),
            "leave" => {
                self.leave(client, &mut out);
                self.send(
                    &mut out,
                    client,
                    &ServerMessage::Rooms {
                        rooms: self.room_list(),
                    },
                );
            }
            "stage" => self.on_stage(client, &message, &mut out),
            "playing" => self.on_playing(client, &message, &mut out),
            _ => {}
        }
        out
    }

    /// Creates a room, leaving the current one first.
    fn on_create(&mut self, client: ClientId, message: &WireMessage, out: &mut Vec<Outgoing>) {
        self.leave(client, out);
        if self.rooms.len() >= MAX_ROOMS {
            self.send(
                out,
                client,
                &ServerMessage::Error {
                    message: String::from("too many rooms"),
                },
            );
            return;
        }
        let id = self.next_room_id;
        self.next_room_id += 1;
        let name = truncate_name(message.name.as_deref().unwrap_or(""));
        let name = if name.is_empty() {
            format!("room {id}")
        } else {
            name
        };
        let stage = message.stage.clone().unwrap_or_else(|| String::from("1"));
        tracing::debug!(id, %name, %stage, "room created");
        self.rooms.push(Room {
            id,
            name,
            stage,
            playing: false,
            host: client,
            guest: None,
        });
        self.members.insert(client, Some(id));
        self.send_room(id, out);
        self.broadcast_rooms(out);
    }

    /// Joins a room as guest after validating it.
    fn on_join(&mut self, client: ClientId, message: &WireMessage, out: &mut Vec<Outgoing>) {
        let room_id = message.room_id;
        let room = room_id.and_then(|id| self.rooms.iter().find(|room| room.id == id));
        let Some(room) = room else {
            self.send(
                out,
                client,
                &ServerMessage::Error {
                    message: String::from("room is gone"),
                },
            );
            self.send(
                out,
                client,
                &ServerMessage::Rooms {
                    rooms: self.room_list(),
                },
            );
            return;
        };
        if room.guest.is_some() || room.host == client {
            self.send(
                out,
                client,
                &ServerMessage::Error {
                    message: String::from("room is full"),
                },
            );
            return;
        }
        let room_id = room.id;
        self.leave(client, out);
        let Some(room) = self.rooms.iter_mut().find(|room| room.id == room_id) else {
            return;
        };
        room.guest = Some(client);
        self.members.insert(client, Some(room_id));
        tracing::debug!(?client, room_id, "guest joined");
        self.send_room(room_id, out);
        self.broadcast_rooms(out);
    }

    /// Host-only stage change, ignored while playing.
    fn on_stage(&mut self, client: ClientId, message: &WireMessage, out: &mut Vec<Outgoing>) {
        let Some(room_id) = self.members.get(&client).copied().flatten() else {
            return;
        };
        let Some(room) = self.rooms.iter_mut().find(|room| room.id == room_id) else {
            return;
        };
        if room.host != client || room.playing {
            return;
        }
        room.stage = message
            .stage
            .clone()
            .unwrap_or_else(|| String::from("undefined"));
        self.send_room(room_id, out);
        self.broadcast_rooms(out);
    }

    /// Host-only playing flag: effective only with a guest.
    fn on_playing(&mut self, client: ClientId, message: &WireMessage, out: &mut Vec<Outgoing>) {
        let Some(room_id) = self.members.get(&client).copied().flatten() else {
            return;
        };
        let Some(room) = self.rooms.iter_mut().find(|room| room.id == room_id) else {
            return;
        };
        if room.host != client {
            return;
        }
        room.playing = room.guest.is_some() && message.playing == Some(true);
        self.send_room(room_id, out);
        self.broadcast_rooms(out);
    }

    /// Forwards a peer message verbatim to the other room member.
    fn forward(&self, client: ClientId, text: &str, out: &mut Vec<Outgoing>) {
        let Some(room_id) = self.members.get(&client).copied().flatten() else {
            return;
        };
        let Some(room) = self.rooms.iter().find(|room| room.id == room_id) else {
            return;
        };
        let peer = if room.host == client {
            room.guest
        } else {
            Some(room.host)
        };
        if let Some(peer) = peer {
            out.push(Outgoing {
                to: peer,
                text: String::from(text),
            });
        }
    }

    /// Leaves the current room, if any, and announces the consequences.
    fn leave(&mut self, client: ClientId, out: &mut Vec<Outgoing>) {
        let Some(room_id) = self.members.get(&client).copied().flatten() else {
            return;
        };
        self.members.insert(client, None);
        if let Some(index) = self.rooms.iter().position(|room| room.id == room_id) {
            if self.rooms[index].host == client {
                let room = self.rooms.remove(index);
                tracing::debug!(room_id, "host left, room dissolved");
                if let Some(guest) = room.guest {
                    self.members.insert(guest, None);
                    self.send(out, guest, &ServerMessage::RoomClosed);
                }
            } else {
                self.rooms[index].guest = None;
                self.rooms[index].playing = false;
                tracing::debug!(room_id, "guest left");
                self.send_room(room_id, out);
            }
        }
        self.broadcast_rooms(out);
    }

    /// Sends the full room state to both seats.
    fn send_room(&self, room_id: u32, out: &mut Vec<Outgoing>) {
        let Some(room) = self.rooms.iter().find(|room| room.id == room_id) else {
            return;
        };
        let info = room.info();
        self.send(
            out,
            room.host,
            &ServerMessage::Room {
                room: info.clone(),
                role: Role::Host,
            },
        );
        if let Some(guest) = room.guest {
            self.send(
                out,
                guest,
                &ServerMessage::Room {
                    room: info,
                    role: Role::Guest,
                },
            );
        }
    }

    /// Sends the room list to every lobby member.
    fn broadcast_rooms(&self, out: &mut Vec<Outgoing>) {
        let rooms = self.room_list();
        for (client, room) in &self.members {
            if room.is_none() {
                self.send(
                    out,
                    *client,
                    &ServerMessage::Rooms {
                        rooms: rooms.clone(),
                    },
                );
            }
        }
    }

    /// Encodes and queues one server message.
    fn send(&self, out: &mut Vec<Outgoing>, to: ClientId, message: &ServerMessage) {
        match message.encode() {
            Ok(text) => out.push(Outgoing { to, text }),
            Err(error) => tracing::error!(%error, "server message failed to encode"),
        }
    }
}

/// Truncates a room name to 12 UTF-16 code units after trimming.
fn truncate_name(name: &str) -> String {
    let units: Vec<u16> = name.trim().encode_utf16().take(MAX_NAME_LENGTH).collect();
    String::from_utf16_lossy(&units)
}

/// Configuration of the relay service.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RelayConfig {
    /// Interface to bind; `0.0.0.0` in host mode.
    pub host: String,
    /// First port to try; 0 binds any free port.
    pub port: u16,
    /// Shareable lobby addresses announced in `hello`.
    pub lan_urls: Vec<String>,
}

impl RelayConfig {
    /// Host mode: every interface, port 8080 and up.
    pub fn host_mode(lan_urls: Vec<String>) -> Self {
        Self {
            host: String::from("0.0.0.0"),
            port: FIRST_PORT,
            lan_urls,
        }
    }
}

/// Binds the first free port starting at the requested one.
fn bind_listener(host: &str, port: u16) -> io::Result<TcpListener> {
    if port == 0 {
        return TcpListener::bind((host, 0));
    }
    let mut last = None;
    for candidate in port..port.saturating_add(100) {
        match TcpListener::bind((host, candidate)) {
            Ok(listener) => return Ok(listener),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or_else(|| io::Error::other("no free port")))
}

/// Event sent from a connection reader to the relay thread.
enum RelayEvent {
    /// A text message arrived.
    Message(ClientId, String),
    /// The connection ended.
    Gone(ClientId),
}

/// Running TCP relay.
///
/// This is a standalone library service: it can run from the host mode or
/// from any development or test adapter independent of the desktop app, and
/// one port serves both the `info` probe and room traffic.
pub struct LanRelay {
    local_addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl LanRelay {
    /// Starts the relay with a configuration.
    pub fn bind(config: &RelayConfig) -> io::Result<Self> {
        let listener = bind_listener(&config.host, config.port)?;
        let local_addr = listener.local_addr()?;
        listener.set_nonblocking(true)?;
        tracing::info!(%local_addr, "relay listening");
        let shutdown = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&shutdown);
        let lan_urls = config.lan_urls.clone();
        let thread = thread::spawn(move || serve(listener, flag, lan_urls));
        Ok(Self {
            local_addr,
            shutdown,
            thread: Some(thread),
        })
    }

    /// Address the relay listens on.
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Stops the relay, dropping every client connection abruptly.
    ///
    /// The listener and every connected socket are closed with no goodbye
    /// message, and no state survives; calling it again is a no-op.
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for LanRelay {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Accepts connections and runs the registry until shutdown.
fn serve(listener: TcpListener, shutdown: Arc<AtomicBool>, lan_urls: Vec<String>) {
    let mut relay = Relay::new(lan_urls);
    let (sender, receiver) = mpsc::channel::<RelayEvent>();
    let mut clients: BTreeMap<ClientId, TcpStream> = BTreeMap::new();
    let mut next_id = 0u64;
    while !shutdown.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let Ok(reader) = stream.try_clone() else {
                    continue;
                };
                next_id += 1;
                let id = ClientId(next_id);
                clients.insert(id, stream);
                tracing::debug!(?id, "client connected");
                let reader_sender = sender.clone();
                thread::spawn(move || read_loop(id, reader, reader_sender));
                let outgoing = relay.connect(id);
                deliver(&mut clients, outgoing);
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) => tracing::error!(%error, "relay accept failed"),
        }
        drain(&receiver, &mut relay, &mut clients);
    }
    for (_, stream) in clients {
        let _ = stream.shutdown(std::net::Shutdown::Both);
    }
    tracing::info!("relay stopped");
}

/// Applies every pending event of the connections.
fn drain(
    receiver: &Receiver<RelayEvent>,
    relay: &mut Relay,
    clients: &mut BTreeMap<ClientId, TcpStream>,
) {
    loop {
        match receiver.recv_timeout(Duration::from_millis(5)) {
            Ok(RelayEvent::Message(id, text)) => {
                let outgoing = relay.handle(id, &text);
                deliver(clients, outgoing);
            }
            Ok(RelayEvent::Gone(id)) => {
                let outgoing = relay.disconnect(id);
                deliver(clients, outgoing);
                clients.remove(&id);
                tracing::debug!(?id, "client disconnected");
            }
            Err(mpsc::RecvTimeoutError::Timeout) => break,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

/// Writes outgoing messages to the connected clients, dropping messages for
/// absent or closed peers.
fn deliver(clients: &mut BTreeMap<ClientId, TcpStream>, outgoing: Vec<Outgoing>) {
    for message in outgoing {
        let Some(stream) = clients.get_mut(&message.to) else {
            continue;
        };
        if let Err(error) = write_frame(stream, &message.text) {
            tracing::debug!(%error, "message dropped");
        }
    }
}

/// Reads frames of one connection and reports them to the relay thread.
fn read_loop(id: ClientId, mut reader: TcpStream, sender: Sender<RelayEvent>) {
    loop {
        match read_frame(&mut reader) {
            Ok(Some(text)) => {
                if sender.send(RelayEvent::Message(id, text)).is_err() {
                    return;
                }
            }
            Ok(None) => break,
            Err(FrameError::NotUtf8) => continue,
            Err(FrameError::TooLarge(length)) => {
                tracing::debug!(length, "oversized message, closing");
                break;
            }
            Err(FrameError::Io(error)) => {
                tracing::debug!(%error, "connection read failed");
                break;
            }
        }
    }
    let _ = sender.send(RelayEvent::Gone(id));
}

#[cfg(test)]
#[path = "../tests/unit/relay.rs"]
mod tests;
