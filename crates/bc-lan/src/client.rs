//! Client session of the LAN lobby and its message routing.
//!
//! The client is a pure state machine: the transport adapter feeds received
//! texts into [`LanClient::handle_message`] and sends the texts returned by the
//! lobby actions. Peer messages are returned to the caller for dispatch to the
//! battle components.

use bc_core::types::SoundName;
use serde::{Deserialize, Serialize};

use crate::frame::{FrameMessage, FrameMirror, SceneFrame};
use crate::protocol::{LanResult, Role, RoomInfo, ServerMessage, WireMessage};

/// Connection status of the lobby.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LanStatus {
    /// No socket.
    #[default]
    Closed,
    /// A socket exists but the relay has not greeted yet.
    Connecting,
    /// The relay sent `hello`.
    Open,
}

/// Shared lobby state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LanState {
    /// Connection status.
    pub status: LanStatus,
    /// Shareable lobby addresses from `hello`.
    pub lan_urls: Vec<String>,
    /// Room list snapshot.
    pub rooms: Vec<RoomInfo>,
    /// Own room, if any.
    pub room: Option<RoomInfo>,
    /// Own seat, if in a room.
    pub role: Option<Role>,
    /// Whether a local battle is running.
    pub playing: bool,
    /// Result of the last LAN game.
    pub last_result: Option<LanResult>,
    /// Last user-facing message.
    pub notice: Option<String>,
}

/// One peer message as a tagged RON map.
///
/// The fields of all peer message kinds are flattened into one struct; unknown
/// fields are ignored. Presence-aware outer options distinguish an absent key
/// (not this message kind, or unchanged) from a present nullable value.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PeerWire {
    /// Message type.
    pub t: String,
    /// Stage of `start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    /// Result of `end`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<LanResult>,
    /// Encoded input of `i`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b: Option<u8>,
    /// Requested pause state of `pause`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<bool>,
    /// Pause owner of `paused`: outer absent on other messages, inner `None`
    /// means the pause was cleared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Option<Role>>,
    /// Scene snapshot of `f`: outer absent on other messages, inner `None`
    /// is a null scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<Option<SceneFrame>>,
    /// Overlay view of `f`, only when it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// Statistics snapshot of `f`: outer absent when unchanged, inner `None`
    /// clears the result page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statistics: Option<Option<String>>,
    /// Sounds played since the previous frame.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<SoundName>,
}

impl PeerWire {
    /// A `start` message.
    pub fn start(stage: &str) -> Self {
        Self {
            t: String::from("start"),
            stage: Some(String::from(stage)),
            ..Self::default()
        }
    }

    /// An `end` message.
    pub fn end(result: LanResult) -> Self {
        Self {
            t: String::from("end"),
            result: Some(result),
            ..Self::default()
        }
    }

    /// An `i` message with one encoded input sample.
    pub fn input(bits: u8) -> Self {
        Self {
            t: String::from("i"),
            b: Some(bits),
            ..Self::default()
        }
    }

    /// A `pause` request of the guest.
    pub fn pause(paused: bool) -> Self {
        Self {
            t: String::from("pause"),
            paused: Some(paused),
            ..Self::default()
        }
    }

    /// A `paused` notification of the host; `by` is `None` when resumed.
    pub fn paused(by: Option<Role>) -> Self {
        Self {
            t: String::from("paused"),
            by: Some(by),
            ..Self::default()
        }
    }

    /// An `f` broadcast frame.
    pub fn frame(message: FrameMessage) -> Self {
        Self {
            t: String::from("f"),
            scene: Some(message.scene),
            view: message.view,
            statistics: message.statistics,
            sounds: message.sounds,
            ..Self::default()
        }
    }

    /// Pause owner carried by a `paused` message, `None` when absent or cleared.
    pub fn paused_by(&self) -> Option<Role> {
        self.by.flatten()
    }

    /// Frame payload of an `f` message, `None` for other message types.
    pub fn frame_message(&self) -> Option<FrameMessage> {
        if self.t != "f" {
            return None;
        }
        Some(FrameMessage {
            scene: self.scene.clone().flatten(),
            view: self.view.clone(),
            statistics: self.statistics.clone(),
            sounds: self.sounds.clone(),
        })
    }

    /// Parses a RON peer message, `None` when it is not one.
    pub fn parse(text: &str) -> Option<Self> {
        ron::from_str(text).ok()
    }

    /// Encodes the message as RON text.
    pub fn encode(&self) -> Result<String, ron::Error> {
        ron::ser::to_string(self)
    }
}

/// Guest-side frame mirror.
///
/// It owns a [`FrameMirror`] created on `start` before any view exists, fed by
/// every `f` payload, and cleared on `end`; frames that arrive before the guest
/// renderer is initialized stay in the mirror.
#[derive(Debug, Default)]
pub struct GuestMirror {
    frame: FrameMirror,
}

impl GuestMirror {
    /// Number of frames applied so far.
    pub fn frames(&self) -> u64 {
        self.frame.frames
    }

    /// Read access to the frame mirror.
    pub fn frame_mirror(&self) -> &FrameMirror {
        &self.frame
    }

    /// Mutable access for the render loop to drain sounds.
    pub fn frame_mirror_mut(&mut self) -> &mut FrameMirror {
        &mut self.frame
    }

    /// Applies one frame message.
    fn apply_frame(&mut self, message: &FrameMessage) {
        self.frame.apply(message);
    }
}

/// LAN client session.
#[derive(Debug)]
pub struct LanClient {
    state: LanState,
    socket_open: bool,
    mirror: Option<GuestMirror>,
}

impl Default for LanClient {
    fn default() -> Self {
        Self::new()
    }
}

impl LanClient {
    /// Creates a disconnected client.
    pub fn new() -> Self {
        Self {
            state: LanState::default(),
            socket_open: false,
            mirror: None,
        }
    }

    /// Shared lobby state.
    pub fn state(&self) -> &LanState {
        &self.state
    }

    /// Guest mirror of the current game, if a game started.
    pub fn mirror(&self) -> Option<&GuestMirror> {
        self.mirror.as_ref()
    }

    /// Mutable guest mirror for the render loop.
    pub fn mirror_mut(&mut self) -> Option<&mut GuestMirror> {
        self.mirror.as_mut()
    }

    /// Whether a socket exists.
    pub fn socket_open(&self) -> bool {
        self.socket_open
    }

    /// Opens the connection; idempotent while a socket exists.
    ///
    /// A retry after a lost connection starts a completely new connection from
    /// the initial state, clearing the previous notice and last game result.
    pub fn connect(&mut self) {
        if self.socket_open {
            return;
        }
        self.socket_open = true;
        self.state = LanState {
            status: LanStatus::Connecting,
            ..LanState::default()
        };
        tracing::debug!("lan client connecting");
    }

    /// Handles an unexpected socket close: the last result survives.
    ///
    /// There is no reconnection logic, session token or room resume: the
    /// state resets to the initial values with status `closed`, the battle
    /// mirror dropped and the notice `connection lost`. It is ignored when no
    /// socket is open.
    pub fn connection_lost(&mut self) {
        if !self.socket_open {
            return;
        }
        self.socket_open = false;
        self.mirror = None;
        let last_result = self.state.last_result.clone();
        self.state = LanState {
            status: LanStatus::Closed,
            last_result,
            notice: Some(String::from("connection lost")),
            ..LanState::default()
        };
        tracing::debug!("lan connection lost");
    }

    /// Closes the connection and clears everything, including the last result.
    pub fn disconnect(&mut self) {
        self.socket_open = false;
        self.mirror = None;
        self.state = LanState::default();
        tracing::debug!("lan client disconnected");
    }

    /// Routes one received text.
    ///
    /// Relay messages update the shared state; peer messages also update it
    /// and are returned for dispatch to the battle components. Peer texts are
    /// classified purely by their `t` field: the sender is not authenticated
    /// and the direction is not checked, preserving the reference relay's
    /// blind-trust policy.
    pub fn handle_message(&mut self, text: &str) -> Option<PeerWire> {
        if let Some(peer) = PeerWire::parse(text) {
            tracing::trace!(kind = %peer.t, "peer message routed");
            self.handle_peer(&peer);
            return Some(peer);
        }
        match ron::from_str::<ServerMessage>(text) {
            Ok(message) => {
                tracing::trace!(?message, "relay message routed");
                self.handle_server(message);
                None
            }
            Err(error) => {
                tracing::debug!(%error, "message dropped");
                None
            }
        }
    }

    /// Applies a relay message to the state.
    fn handle_server(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::Hello { lan_urls } => {
                self.state.status = LanStatus::Open;
                self.state.lan_urls = lan_urls;
            }
            ServerMessage::Rooms { rooms } => self.state.rooms = rooms,
            ServerMessage::Room { room, role } => {
                let same_room = self.state.room.as_ref().map(|current| current.id) == Some(room.id);
                let previous = self
                    .state
                    .room
                    .as_ref()
                    .map_or(0, |current| current.players);
                let partner_left = same_room && previous == 2 && room.players < 2;
                let partner_joined = same_room && previous < 2 && room.players == 2;
                let mut notice = if same_room && !partner_joined {
                    self.state.notice.clone()
                } else {
                    None
                };
                if partner_left {
                    notice = Some(String::from(if self.state.playing {
                        "Ⅱp left the battle"
                    } else {
                        "Ⅱp left"
                    }));
                }
                if partner_left {
                    self.state.playing = false;
                }
                self.state.notice = notice;
                self.state.room = Some(room);
                self.state.role = Some(role);
            }
            ServerMessage::RoomClosed => {
                self.mirror = None;
                self.state.room = None;
                self.state.role = None;
                self.state.playing = false;
                self.state.notice = Some(String::from("Ⅰp left, room closed"));
            }
            ServerMessage::Error { message } => self.state.notice = Some(message),
            ServerMessage::Info { .. } => {}
        }
    }

    /// Applies a peer message to the state.
    fn handle_peer(&mut self, peer: &PeerWire) {
        match peer.t.as_str() {
            "start" => {
                self.mirror = Some(GuestMirror::default());
                self.state.playing = true;
                self.state.notice = None;
                self.state.last_result = None;
                tracing::debug!("guest mirror created");
            }
            "f" => {
                if let Some(mirror) = &mut self.mirror {
                    if let Some(message) = peer.frame_message() {
                        mirror.apply_frame(&message);
                    }
                }
            }
            "end" => {
                self.mirror = None;
                self.state.playing = false;
                self.state.last_result = peer.result.clone();
                tracing::debug!("guest mirror cleared");
            }
            _ => {}
        }
    }

    /// Sends a text only while the socket is open.
    fn send(&self, text: String) -> Option<String> {
        if self.socket_open {
            Some(text)
        } else {
            None
        }
    }

    /// Encodes and sends a control message.
    fn send_control(&self, message: &WireMessage) -> Option<String> {
        match message.encode() {
            Ok(text) => self.send(text),
            Err(error) => {
                tracing::error!(%error, "control message failed to encode");
                None
            }
        }
    }

    /// Creates a room and clears the notice and last result.
    pub fn create_room(&mut self, name: &str, stage: &str) -> Option<String> {
        self.state.notice = None;
        self.state.last_result = None;
        self.send_control(&WireMessage::create(name, stage))
    }

    /// Joins a room and clears the notice and last result.
    pub fn join_room(&mut self, room_id: u32) -> Option<String> {
        self.state.notice = None;
        self.state.last_result = None;
        self.send_control(&WireMessage::join(room_id))
    }

    /// Leaves the room immediately, without waiting for the relay.
    ///
    /// No-op outside a room. Clears the mirror and the local room state but
    /// keeps the notice.
    pub fn leave_room(&mut self) -> Option<String> {
        self.state.room.as_ref()?;
        self.mirror = None;
        let text = self.send_control(&WireMessage::leave());
        self.state.room = None;
        self.state.role = None;
        self.state.playing = false;
        self.state.last_result = None;
        tracing::debug!("lan room left locally");
        text
    }

    /// Asks the relay to change the room stage.
    pub fn set_room_stage(&mut self, stage: &str) -> Option<String> {
        self.send_control(&WireMessage::stage(stage))
    }

    /// Host-only start: sends `start` to the guest, then `playing` to the
    /// relay, and marks the battle as running.
    pub fn start_game(&mut self) -> Vec<String> {
        let Some(room) = self.state.room.clone() else {
            return Vec::new();
        };
        if self.state.role != Some(Role::Host) || room.players < 2 || room.playing {
            return Vec::new();
        }
        let mut out = Vec::new();
        match PeerWire::start(&room.stage).encode() {
            Ok(text) => out.extend(self.send(text)),
            Err(error) => tracing::error!(%error, "start message failed to encode"),
        }
        out.extend(self.send_control(&WireMessage::playing(true)));
        self.state.playing = true;
        self.state.notice = None;
        self.state.last_result = None;
        tracing::debug!(stage = %room.stage, "lan game started");
        out
    }

    /// Reports the end of the battle to the guest and the relay.
    ///
    /// The caller records the scores and calls this once per game.
    pub fn finish_game(&mut self, result: LanResult) -> Vec<String> {
        let mut out = Vec::new();
        match PeerWire::end(result.clone()).encode() {
            Ok(text) => out.extend(self.send(text)),
            Err(error) => tracing::error!(%error, "end message failed to encode"),
        }
        out.extend(self.send_control(&WireMessage::playing(false)));
        self.state.playing = false;
        self.state.last_result = Some(result);
        tracing::debug!("lan game finished");
        out
    }
}

#[cfg(test)]
#[path = "../tests/unit/client.rs"]
mod tests;
