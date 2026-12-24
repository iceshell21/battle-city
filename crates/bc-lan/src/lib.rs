//! LAN multiplayer support: the wire protocol, the message framing and the
//! relay that pairs two clients into a room and forwards their traffic.
//!
//! The native transport is TCP carrying length-prefixed RON text. The relay
//! owns no game state: it only keeps rooms and forwards peer messages, exactly
//! like the reference relay.

pub mod battle;
pub mod client;
pub mod frame;
pub mod input;
pub mod lobby;
pub mod pause;
pub mod protocol;
pub mod relay;
pub mod wire;

pub use battle::{
    host_players, host_start_stage, pause_ui, GuestInputLoop, GuestRenderLoop, GuestRenderUpdate,
    HostBattle, LanPauseItem, PauseMenuUi, PauseUi, STEP_MS,
};
pub use client::{GuestMirror, LanClient, LanState, LanStatus, PeerWire};
pub use frame::{
    pack_bits, unpack_bits, FrameMessage, FrameMirror, MapFrame, SceneEncoder, SceneFrame,
    SceneMirror, TerrainDelta,
};
pub use input::{decode_input, encode_input, sample_input, HostInput, InputSample, REMOTE_CONTROL};
pub use lobby::{
    result_line, room_status, seats, ConnectionFocus, CreateFocus, CreateForm, ListFocus, Lobby,
    LobbyAction, LobbyKey, LobbyPage, LobbyScreen, NameKey, RoomFocus, Seat,
};
pub use pause::{next_paused_by, GuestPause, HostPause, PauseRequest};
pub use protocol::{
    LanResult, MessageTag, Role, RoomInfo, RoomStatus, ServerMessage, WireMessage, CONTROL_TYPES,
    INFO_TYPE, LAN_INFO_PATH, LAN_PATH, MAX_MESSAGE_BYTES,
};
pub use relay::{
    lan_addresses, rank_address, share_address, ClientId, LanRelay, Outgoing, Relay, RelayConfig,
    MAX_NAME_LENGTH, MAX_ROOMS,
};
pub use wire::{read_frame, write_frame, FrameError, LENGTH_BYTES};
