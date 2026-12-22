//! Wire protocol of the LAN relay.
//!
//! Messages are RON text. Relay-originated messages are the [`ServerMessage`]
//! enum; client messages are a tagged [`WireMessage`] whose `t` field decides
//! whether the relay handles it ([`CONTROL_TYPES`]) or forwards it verbatim to
//! the other member of the room.

use serde::{Deserialize, Serialize};

/// Path of the control socket in the web adapter.
pub const LAN_PATH: &str = "/lan";
/// Path of the availability probe in the web adapter.
pub const LAN_INFO_PATH: &str = "/lan/info";
/// Maximum size of one message payload in bytes.
pub const MAX_MESSAGE_BYTES: usize = 1 << 20;
/// Message types the relay handles itself.
pub const CONTROL_TYPES: [&str; 5] = ["create", "join", "leave", "stage", "playing"];
/// Native availability probe type.
pub const INFO_TYPE: &str = "info";

/// Which seat of a room a client holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    /// Creator of the room, runs the authoritative engine.
    Host,
    /// Second player, mirrors the host's frames.
    Guest,
}

/// One room of the lobby list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomInfo {
    /// Never-reused room id.
    pub id: u32,
    /// Display name.
    pub name: String,
    /// Starting stage name.
    pub stage: String,
    /// Occupied seats, 1 or 2.
    pub players: u8,
    /// Whether a battle is running.
    pub playing: bool,
}

/// Lobby status label of a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomStatus {
    /// A battle is running.
    Playing,
    /// One player is waiting.
    Waiting,
    /// Both seats are taken but no battle runs.
    Full,
}

impl RoomInfo {
    /// Whether the room can be joined: a free seat and no running battle.
    pub fn joinable(&self) -> bool {
        self.players < 2 && !self.playing
    }

    /// Status label shown in the lobby.
    pub fn status(&self) -> RoomStatus {
        if self.playing {
            RoomStatus::Playing
        } else if self.players < 2 {
            RoomStatus::Waiting
        } else {
            RoomStatus::Full
        }
    }
}

/// Result of a whole LAN game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanResult {
    /// Stage the game ended on.
    pub stage_name: String,
    /// Final scores.
    pub scores: Vec<u32>,
    /// Whether every stage was cleared.
    pub cleared: bool,
}

/// Messages the relay sends to a client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMessage {
    /// First message after connecting: shareable lobby addresses.
    Hello {
        /// Addresses other machines can use.
        lan_urls: Vec<String>,
    },
    /// Full room-list snapshot.
    Rooms {
        /// Rooms in creation order.
        rooms: Vec<RoomInfo>,
    },
    /// Full state of the recipient's own room.
    Room {
        /// Current room.
        room: RoomInfo,
        /// Seat of the recipient.
        role: Role,
    },
    /// The host left and the room was dissolved.
    RoomClosed,
    /// A control request was refused.
    Error {
        /// Human-readable reason.
        message: String,
    },
    /// Answer of the native availability probe.
    Info {
        /// Number of rooms currently open.
        rooms: u32,
    },
}

impl ServerMessage {
    /// Encodes the message as RON text.
    pub fn encode(&self) -> Result<String, ron::Error> {
        ron::ser::to_string(self)
    }
}

/// Minimal tag of any client message, used to classify it before deciding
/// whether the relay handles it or forwards it verbatim.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageTag {
    /// Message type; empty when the payload has no `t` field.
    #[serde(default)]
    pub t: String,
}

impl MessageTag {
    /// Parses the tag of a RON payload, `None` when it is not a RON map.
    pub fn parse(text: &str) -> Option<Self> {
        ron::from_str(text).ok()
    }
}

/// One message sent by a client.
///
/// Only `t` is interpreted by the relay; the other fields belong to the
/// matching control type. Peer messages use their own shape and are forwarded
/// verbatim, so this type never has to represent them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireMessage {
    /// Message type.
    pub t: String,
    /// Room name of `create`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Stage of `create` and `stage`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    /// Target room of `join`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<u32>,
    /// Flag of `playing`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playing: Option<bool>,
}

impl WireMessage {
    /// A `create` request.
    pub fn create(name: &str, stage: &str) -> Self {
        Self {
            t: String::from("create"),
            name: Some(String::from(name)),
            stage: Some(String::from(stage)),
            ..Self::default()
        }
    }

    /// A `join` request.
    pub fn join(room_id: u32) -> Self {
        Self {
            t: String::from("join"),
            room_id: Some(room_id),
            ..Self::default()
        }
    }

    /// A `leave` request.
    pub fn leave() -> Self {
        Self {
            t: String::from("leave"),
            ..Self::default()
        }
    }

    /// A `stage` request.
    pub fn stage(stage: &str) -> Self {
        Self {
            t: String::from("stage"),
            stage: Some(String::from(stage)),
            ..Self::default()
        }
    }

    /// A `playing` request.
    pub fn playing(playing: bool) -> Self {
        Self {
            t: String::from("playing"),
            playing: Some(playing),
            ..Self::default()
        }
    }

    /// The native availability probe.
    pub fn info() -> Self {
        Self {
            t: String::from(INFO_TYPE),
            ..Self::default()
        }
    }

    /// Whether the relay handles this message itself.
    pub fn is_control(&self) -> bool {
        CONTROL_TYPES.contains(&self.t.as_str())
    }

    /// Whether this is the native availability probe.
    pub fn is_info(&self) -> bool {
        self.t == INFO_TYPE
    }

    /// Parses a RON message, `None` when malformed.
    pub fn parse(text: &str) -> Option<Self> {
        ron::from_str(text).ok()
    }

    /// Encodes the message as RON text.
    pub fn encode(&self) -> Result<String, ron::Error> {
        ron::ser::to_string(self)
    }
}

#[cfg(test)]
#[path = "../tests/unit/protocol.rs"]
mod tests;
