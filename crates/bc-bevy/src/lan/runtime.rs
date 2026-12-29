//! LAN runtime: session state, route synchronization and battle adapters.
//!
//! The runtime owns the pure client, lobby model, stage catalog and optional
//! host or guest battle adapter. Every operation returns a [`LanOutput`]
//! (wire frames, sounds and transport or view flags) so the session rules can
//! be tested without sockets or a window.

use std::collections::VecDeque;

use bc_core::map::{ParsedStage, StageRegistry};
use bc_core::types::{AudioPort, RawStageConfig, SoundName};
use bc_lan::{
    ConnectionFocus, CreateFocus, LanClient, LanPauseItem, LanResult, LanState, LanStatus,
    ListFocus, Lobby, LobbyAction, LobbyKey, LobbyPage, LobbyScreen, NameKey, PauseRequest,
    PeerWire, Role, RoomFocus,
};
use bevy::input::keyboard::{KeyCode as PhysicalKey, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::window::WindowFocused;

use crate::audio::AudioManager;
use crate::input::Bindings;
use crate::lan::battle::{GuestBattleRuntime, HostBattleRuntime};
use crate::lan::lobby::{
    lobby_key_from_menu, lobby_view_page, name_key_from_key, page_view, render_lobby_canvas,
};
use crate::lan::transport::{relay_address, RelayHost, Transport, TransportEvent};
use crate::render::atlas::{image_from_canvas, SharedAtlas};
use crate::render::hud::{HudView, LobbyLayer};
use crate::render::stage::{mount_preview, StageView};
use crate::render::ui::BLINK_PERIOD;
use crate::render::{RenderSet, ZOOM_LEVEL};
use crate::screens::battle::{
    stage_sequence, BattleSeed, BattleSet, PauseOverlay, StatisticsOverlay,
};
use crate::screens::pause::{item_hit, menu_key as pause_menu_key};
use crate::screens::route::{LobbyView, Route, RouteHistory};
use crate::store::UiStore;

/// Result of one runtime operation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LanOutput {
    /// Wire frames to send through the transport.
    pub frames: Vec<String>,
    /// Sounds requested by the operation.
    pub sounds: Vec<SoundName>,
    /// Open or replace the transport connection.
    pub connect: bool,
    /// Close and drop the transport connection.
    pub disconnect: bool,
    /// Reset shared battle views to the idle preview.
    pub reset_views: bool,
    /// Finished game result reported by a LAN battle.
    pub result: Option<LanResult>,
}

impl LanOutput {
    /// Merges another operation result into this one.
    fn extend(&mut self, other: Self) {
        self.frames.extend(other.frames);
        self.sounds.extend(other.sounds);
        self.connect |= other.connect;
        self.disconnect |= other.disconnect;
        self.reset_views |= other.reset_views;
        if other.result.is_some() {
            self.result = other.result;
        }
    }

    /// Pushes an optional encoded frame.
    fn push_frame(&mut self, frame: Option<String>) {
        if let Some(text) = frame {
            self.frames.push(text);
        }
    }

    /// Encodes and pushes one peer wire message.
    fn push_wire(&mut self, wire: PeerWire) {
        match wire.encode() {
            Ok(text) => self.frames.push(text),
            Err(error) => bevy::log::error!(%error, "LAN peer message failed to encode"),
        }
    }
}

/// Active LAN battle adapter of one role.
pub enum LanBattle {
    /// Host: authoritative simulation.
    Host(Box<HostBattleRuntime>),
    /// Guest: mirrored presentation and local input loop.
    Guest(Box<GuestBattleRuntime>),
}

/// LAN session state driven by routes, keys and transport events.
pub struct LanRuntime {
    client: LanClient,
    lobby: Lobby,
    battle: Option<LanBattle>,
    stages: Vec<ParsedStage>,
    stage_names: Vec<String>,
    in_lobby: bool,
}

impl Default for LanRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl LanRuntime {
    /// Creates a disconnected runtime outside the lobby.
    pub fn new() -> Self {
        Self {
            client: LanClient::new(),
            lobby: Lobby::new(),
            battle: None,
            stages: Vec::new(),
            stage_names: Vec::new(),
            in_lobby: false,
        }
    }

    /// Loads built-in and user stages into the catalog.
    ///
    /// Returns false when the built-in registry cannot be loaded.
    pub fn load_stages(&mut self, custom: &[RawStageConfig]) -> bool {
        let registry = match StageRegistry::builtin() {
            Ok(registry) => registry,
            Err(error) => {
                bevy::log::error!(%error, "LAN stage registry failed to load");
                return false;
            }
        };
        let stages = stage_sequence(&registry, custom);
        let ok = !stages.is_empty();
        bevy::log::debug!(stages = stages.len(), "LAN stage catalog loaded");
        self.set_stages(stages);
        ok
    }

    /// Replaces the stage catalog directly.
    pub fn set_stages(&mut self, stages: Vec<ParsedStage>) {
        self.stage_names = stages.iter().map(|stage| stage.name.clone()).collect();
        self.stages = stages;
    }

    /// Shared LAN client state and operations.
    pub fn client(&self) -> &LanClient {
        &self.client
    }

    /// Lobby navigation model.
    pub fn lobby(&self) -> &Lobby {
        &self.lobby
    }

    /// Active battle adapter, if any.
    pub fn battle(&self) -> Option<&LanBattle> {
        self.battle.as_ref()
    }

    /// Loaded stage catalog.
    pub fn stages(&self) -> &[ParsedStage] {
        &self.stages
    }

    /// Current lobby screen, if the lobby is mounted.
    pub fn screen(&self) -> Option<LobbyScreen> {
        if self.in_lobby {
            self.lobby.screen(self.client.state())
        } else {
            None
        }
    }

    /// Whether the lobby route is mounted.
    pub fn in_lobby(&self) -> bool {
        self.in_lobby
    }

    /// Whether the room name input is currently editing.
    pub fn create_editing(&self) -> bool {
        self.lobby.page == LobbyPage::Create && self.lobby.create.editing
    }

    /// Synchronizes the runtime with the current route.
    pub fn sync_route(
        &mut self,
        history: &mut RouteHistory,
        custom_stages: &[RawStageConfig],
    ) -> LanOutput {
        let mut out = LanOutput::default();
        let route = history.current().cloned().unwrap_or_default();
        match route {
            Route::Lobby { view } => {
                if !self.in_lobby {
                    self.in_lobby = true;
                    self.lobby = Lobby::new();
                    self.battle = None;
                    self.load_stages(custom_stages);
                    if !self.client.socket_open() {
                        self.client.connect();
                        out.connect = true;
                        bevy::log::debug!("LAN lobby mounted, connecting");
                    }
                }
                let _ = view;
                let membership = self.lobby.membership_changed(self.client.state());
                let follow = self.apply_action(membership, history);
                out.extend(follow);
                let view = match history.current() {
                    Some(Route::Lobby { view }) => *view,
                    _ => return out,
                };
                self.sync_view(view, history, &mut out);
            }
            _ => {
                if self.in_lobby {
                    self.leave_lobby(&mut out);
                    bevy::log::debug!("LAN lobby unmounted, disconnected");
                }
            }
        }
        out
    }

    /// Applies the lobby view named by the route.
    fn sync_view(&mut self, view: LobbyView, history: &mut RouteHistory, out: &mut LanOutput) {
        if view == LobbyView::Room && self.client.state().room.is_none() {
            history.replace(Route::Lobby {
                view: LobbyView::List,
            });
            let action = self
                .lobby
                .page_changed(LobbyPage::List, self.client.state());
            let follow = self.apply_action(action, history);
            out.extend(follow);
            return;
        }
        let page = lobby_view_page(view);
        if self.lobby.page != page {
            let action = self.lobby.page_changed(page, self.client.state());
            let follow = self.apply_action(action, history);
            out.extend(follow);
        }
    }

    /// Disconnects the client, drops the battle and resets lobby state.
    fn leave_lobby(&mut self, out: &mut LanOutput) {
        self.in_lobby = false;
        self.client.disconnect();
        self.battle = None;
        self.lobby = Lobby::new();
        out.disconnect = true;
        out.reset_views = true;
    }

    /// Applies a room membership change to the lobby and route.
    pub fn sync_membership(&mut self, history: &mut RouteHistory) -> LanOutput {
        let action = self.lobby.membership_changed(self.client.state());
        self.apply_action(action, history)
    }

    /// Executes a lobby action against the client, route and battle state.
    pub fn apply_action(&mut self, action: LobbyAction, history: &mut RouteHistory) -> LanOutput {
        let mut out = LanOutput::default();
        match action {
            LobbyAction::None => {}
            LobbyAction::Connect => {
                if !self.client.socket_open() {
                    self.client.connect();
                    out.connect = true;
                    bevy::log::debug!("LAN lobby retry requested");
                }
            }
            LobbyAction::Navigate(page) => {
                let follow = self.lobby.page_changed(page, self.client.state());
                history.replace(Route::Lobby {
                    view: page_view(page),
                });
                let merged = self.apply_action(follow, history);
                out.extend(merged);
            }
            LobbyAction::Back => {
                self.leave_lobby(&mut out);
                history.replace(Route::Title);
                bevy::log::debug!("LAN lobby left for title");
            }
            LobbyAction::Join(id) => {
                let frame = self.client.join_room(id);
                out.push_frame(frame);
                bevy::log::debug!(room = id, "LAN join sent");
            }
            LobbyAction::Leave => {
                let frame = self.client.leave_room();
                out.push_frame(frame);
                if self.battle.take().is_some() {
                    out.reset_views = true;
                }
                let nav = self.lobby.membership_changed(self.client.state());
                let merged = self.apply_action(nav, history);
                out.extend(merged);
                bevy::log::debug!("LAN room left");
            }
            LobbyAction::Create { name, stage } => {
                let frame = self.client.create_room(&name, &stage);
                out.push_frame(frame);
                bevy::log::debug!(%name, %stage, "LAN room creation sent");
            }
            LobbyAction::SetStage(stage) => {
                let frame = self.client.set_room_stage(&stage);
                out.push_frame(frame);
                bevy::log::debug!(%stage, "LAN room stage sent");
            }
            LobbyAction::Start => {
                out.frames.extend(self.client.start_game());
                bevy::log::debug!("LAN host start requested");
            }
        }
        out
    }

    /// Routes one received relay or peer text through the client.
    pub fn handle_text(&mut self, text: &str, history: &mut RouteHistory) -> LanOutput {
        let mut out = LanOutput::default();
        if let Some(peer) = self.client.handle_message(text) {
            self.dispatch_peer(&peer, &mut out);
        }
        if matches!(self.battle, Some(LanBattle::Guest(_))) && !self.client.state().playing {
            out.result = self.client.state().last_result.clone();
            self.battle = None;
            out.reset_views = true;
            bevy::log::debug!("LAN guest battle ended");
        }
        let membership = self.lobby.membership_changed(self.client.state());
        let follow = self.apply_action(membership, history);
        out.extend(follow);
        out
    }

    /// Dispatches one peer message to the active battle adapter.
    fn dispatch_peer(&mut self, peer: &PeerWire, out: &mut LanOutput) {
        match self.battle.as_mut() {
            Some(LanBattle::Host(host)) => {
                if let Some(reply) = host.handle_peer(peer) {
                    out.push_wire(reply);
                    out.sounds.push(SoundName::Pause);
                }
            }
            Some(LanBattle::Guest(guest)) => {
                if guest.handle_peer(peer) {
                    out.sounds.push(SoundName::Pause);
                }
            }
            None => {}
        }
    }

    /// Handles an unexpected transport close.
    pub fn connection_lost(&mut self, history: &mut RouteHistory) -> LanOutput {
        let mut out = LanOutput::default();
        if !self.client.socket_open() {
            return out;
        }
        self.client.connection_lost();
        if self.battle.take().is_some() {
            out.reset_views = true;
        }
        out.disconnect = true;
        let action = self.lobby.membership_changed(self.client.state());
        let follow = self.apply_action(action, history);
        out.extend(follow);
        bevy::log::debug!("LAN connection lost");
        out
    }

    /// Handles one lobby menu key on the current page.
    pub fn lobby_key(&mut self, key: LobbyKey, history: &mut RouteHistory) -> LanOutput {
        let state = self.client.state();
        let action = if state.status != LanStatus::Open {
            self.lobby.handle_key(key, state, &state.rooms)
        } else {
            match self.lobby.page {
                LobbyPage::List => self.lobby.handle_key(key, state, &state.rooms),
                LobbyPage::Create => self.lobby.handle_create_key(key, &self.stage_names),
                LobbyPage::Room => self.lobby.handle_room_key(key, state, &self.stage_names),
            }
        };
        self.apply_action(action, history)
    }

    /// Applies one text-input key to the room name field.
    pub fn create_name_key(&mut self, key: NameKey) {
        self.lobby.create.name_key(key);
    }

    /// Mounts or unmounts the battle adapter for the current lobby screen.
    pub fn sync_battle_mount(
        &mut self,
        now_ms: f64,
        bindings: &Bindings,
        seed: Option<u32>,
    ) -> LanOutput {
        let mut out = LanOutput::default();
        match self.screen() {
            Some(LobbyScreen::HostBattle) => {
                if !matches!(self.battle, Some(LanBattle::Host(_))) {
                    let stage = self
                        .client
                        .state()
                        .room
                        .as_ref()
                        .map(|room| room.stage.clone())
                        .unwrap_or_else(|| String::from("1"));
                    let seed = seed.unwrap_or_else(clock_seed);
                    let host = HostBattleRuntime::new(
                        self.stages.clone(),
                        &stage,
                        bindings.players[0],
                        seed,
                    );
                    self.battle = Some(LanBattle::Host(Box::new(host)));
                    out.reset_views = true;
                    bevy::log::debug!(%stage, seed, "LAN host battle mounted");
                }
            }
            Some(LobbyScreen::GuestBattle) => {
                if !matches!(self.battle, Some(LanBattle::Guest(_))) {
                    let mut guest = GuestBattleRuntime::new(bindings.players[0]);
                    guest.start(now_ms);
                    self.battle = Some(LanBattle::Guest(Box::new(guest)));
                    out.reset_views = true;
                    bevy::log::debug!(now_ms, "LAN guest battle mounted");
                }
            }
            _ => {
                if self.battle.take().is_some() {
                    out.reset_views = true;
                    bevy::log::debug!("LAN battle unmounted");
                }
            }
        }
        out
    }

    /// Feeds one physical key to the active battle input manager.
    ///
    /// Keys are ignored while the battle is paused.
    pub fn battle_apply_key(&mut self, physical: PhysicalKey, pressed: bool) -> bool {
        match self.battle.as_mut() {
            Some(LanBattle::Host(host)) => {
                if host.battle().paused() {
                    return false;
                }
                host.apply_key(physical, pressed)
            }
            Some(LanBattle::Guest(guest)) => {
                if guest.paused() {
                    return false;
                }
                guest.apply_key(physical, pressed)
            }
            None => false,
        }
    }

    /// Whether the local side currently owns the pause menu.
    pub fn local_pause_owned(&self) -> bool {
        match self.battle.as_ref() {
            Some(LanBattle::Host(host)) => host.battle().pause_owner() == Some(Role::Host),
            Some(LanBattle::Guest(guest)) => guest.paused_by() == Some(Role::Guest),
            None => false,
        }
    }

    /// Escape toggle or pause request of the active battle.
    pub fn battle_escape(&mut self) -> LanOutput {
        let mut out = LanOutput::default();
        match self.battle.as_mut() {
            Some(LanBattle::Host(host)) => {
                if let Some(reply) = host.toggle_pause() {
                    out.push_wire(reply);
                    out.sounds.push(SoundName::Pause);
                }
            }
            Some(LanBattle::Guest(guest)) => {
                let wire = guest.toggle_pause();
                out.push_wire(wire);
            }
            None => {}
        }
        out
    }

    /// Window-focus-loss pause request of the active battle.
    pub fn battle_background(&mut self) -> LanOutput {
        let mut out = LanOutput::default();
        match self.battle.as_mut() {
            Some(LanBattle::Host(host)) => {
                if let Some(reply) = host.background_pause() {
                    out.push_wire(reply);
                    out.sounds.push(SoundName::Pause);
                }
            }
            Some(LanBattle::Guest(guest)) => {
                let wire = guest.background_pause();
                out.push_wire(wire);
            }
            None => {}
        }
        out
    }

    /// Applies one pause-menu key while the local side owns the pause.
    pub fn battle_pause_key(
        &mut self,
        key: crate::screens::pause::MenuKey,
        history: &mut RouteHistory,
    ) -> LanOutput {
        let item = match self.battle.as_mut() {
            Some(LanBattle::Host(host)) => host.pause_key(key),
            Some(LanBattle::Guest(guest)) => guest.pause_key(key),
            None => None,
        };
        match item {
            Some(item) => self.battle_pause_item(item, history),
            None => LanOutput::default(),
        }
    }

    /// Highlights one pause-menu entry.
    pub fn battle_hover(&mut self, index: usize) {
        match self.battle.as_mut() {
            Some(LanBattle::Host(host)) => host.pause_hover(index),
            Some(LanBattle::Guest(guest)) => guest.pause_hover(index),
            None => {}
        }
    }

    /// Applies one chosen pause-menu item.
    pub fn battle_pause_item(
        &mut self,
        item: LanPauseItem,
        history: &mut RouteHistory,
    ) -> LanOutput {
        let mut out = LanOutput::default();
        match item {
            LanPauseItem::Resume => match self.battle.as_mut() {
                Some(LanBattle::Host(host)) => {
                    if let Some(reply) = host.request_pause(PauseRequest::MenuResume) {
                        out.push_wire(reply);
                        out.sounds.push(SoundName::Pause);
                    }
                }
                Some(LanBattle::Guest(guest)) => {
                    let wire = guest.toggle_pause();
                    out.push_wire(wire);
                }
                None => {}
            },
            LanPauseItem::LeaveRoom => {
                let follow = self.apply_action(LobbyAction::Leave, history);
                out.extend(follow);
            }
        }
        out
    }

    /// Advances the guest input loop and returns its input messages.
    pub fn guest_advance_input(&mut self, now_ms: f64) -> LanOutput {
        let mut out = LanOutput::default();
        if let Some(LanBattle::Guest(guest)) = self.battle.as_mut() {
            let wires = guest.advance_input(now_ms);
            for wire in wires {
                out.push_wire(wire);
            }
        }
        out
    }

    /// Advances the host simulation by one fixed logic step.
    pub fn host_step(&mut self, audio: &mut dyn AudioPort) {
        if let Some(LanBattle::Host(host)) = self.battle.as_mut() {
            host.step(audio);
        }
    }

    /// Presents the active battle into the shared views and broadcasts frames.
    pub fn present_battle(
        &mut self,
        stage: &mut StageView,
        hud: &mut HudView,
        statistics: &mut StatisticsOverlay,
        pause: &mut PauseOverlay,
        hi_score: u32,
        history: &mut RouteHistory,
    ) -> LanOutput {
        let mut out = LanOutput::default();
        let mut host_result = None;
        if let Some(LanBattle::Host(host)) = self.battle.as_mut() {
            let update = host.present(stage, hud, statistics, pause, hi_score);
            if let Some(frame) = update.frame {
                out.push_wire(PeerWire::frame(frame));
            }
            host_result = update.result;
        }
        if let Some(result) = host_result {
            let follow = self.finish_host(result, history);
            out.extend(follow);
            return out;
        }
        let mut guest_end = None;
        if let Some(LanBattle::Guest(_)) = self.battle.as_ref() {
            let state = self.client.state();
            if !state.playing {
                guest_end = Some(state.last_result.clone());
            }
        }
        if let Some(result) = guest_end {
            if let Some(result) = result {
                out.result = Some(result);
            }
            self.battle = None;
            out.reset_views = true;
            let membership = self.lobby.membership_changed(self.client.state());
            let follow = self.apply_action(membership, history);
            out.extend(follow);
            bevy::log::debug!("LAN guest battle ended");
            return out;
        }
        if let Some(LanBattle::Guest(guest)) = self.battle.as_mut() {
            if let Some(mirror) = self.client.mirror_mut() {
                let update = guest.present(
                    mirror.frame_mirror_mut(),
                    stage,
                    hud,
                    statistics,
                    pause,
                    true,
                );
                out.sounds.extend(update.sounds);
            }
        }
        out
    }

    /// Reports the host result to the guest and relay, then returns to room.
    fn finish_host(&mut self, result: LanResult, history: &mut RouteHistory) -> LanOutput {
        let mut out = LanOutput::default();
        out.frames.extend(self.client.finish_game(result.clone()));
        out.result = Some(result);
        self.battle = None;
        out.reset_views = true;
        let membership = self.lobby.membership_changed(self.client.state());
        let follow = self.apply_action(membership, history);
        out.extend(follow);
        bevy::log::info!("LAN host battle finished");
        out
    }
}

/// Seed derived from the wall clock when no seeded override is set.
fn clock_seed() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.subsec_nanos())
        .unwrap_or(0)
}

/// How the transport resource reaches the relay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LanTransportMode {
    /// Real TCP connection to the configured relay.
    #[default]
    Tcp,
    /// In-memory seam for tests: no socket threads, events are pushed by the
    /// test and outgoing frames are recorded.
    Manual,
}

/// Relay link owned by the presentation app.
///
/// The socket thread receiver is `Send` but not `Sync`, so the link is stored
/// as a non-send resource and only touched from the main-thread LAN systems.
#[derive(Default)]
pub struct LanTransport {
    mode: LanTransportMode,
    connection: Option<Transport>,
    incoming: VecDeque<TransportEvent>,
    sent: Vec<String>,
    connects: u32,
    disconnects: u32,
}

impl LanTransport {
    /// Creates a TCP transport resource.
    pub fn tcp() -> Self {
        Self::default()
    }

    /// Creates an in-memory transport for tests.
    pub fn manual() -> Self {
        Self {
            mode: LanTransportMode::Manual,
            ..Self::default()
        }
    }

    /// Configured transport mode.
    pub fn mode(&self) -> LanTransportMode {
        self.mode
    }

    /// Opens a connection to the configured relay.
    pub fn connect(&mut self) {
        self.connects += 1;
        match self.mode {
            LanTransportMode::Tcp => {
                if let Some(mut old) = self.connection.take() {
                    old.close();
                }
                let address = relay_address();
                bevy::log::debug!(%address, "LAN transport connecting");
                self.connection = Some(Transport::connect(&address));
            }
            LanTransportMode::Manual => {}
        }
    }

    /// Closes the connection and drops pending events.
    pub fn disconnect(&mut self) {
        self.disconnects += 1;
        if let Some(mut connection) = self.connection.take() {
            connection.close();
        }
        self.incoming.clear();
    }

    /// Sends one encoded frame.
    pub fn send(&mut self, text: String) {
        if self.mode == LanTransportMode::Manual {
            self.sent.push(text);
            return;
        }
        match &self.connection {
            Some(connection) => {
                if !connection.send(text) {
                    bevy::log::debug!("LAN frame dropped, transport is closed");
                }
            }
            None => bevy::log::debug!("LAN frame dropped, transport is not connected"),
        }
    }

    /// Pops the next pending transport event.
    pub fn poll(&mut self) -> Option<TransportEvent> {
        if let Some(event) = self.incoming.pop_front() {
            return Some(event);
        }
        self.connection.as_ref().and_then(Transport::try_recv)
    }

    /// Queues one incoming event; used by the manual test seam.
    pub fn push_incoming(&mut self, event: TransportEvent) {
        self.incoming.push_back(event);
    }

    /// Outgoing frames recorded in manual mode.
    pub fn sent(&self) -> &[String] {
        &self.sent
    }

    /// Takes every frame recorded in manual mode.
    pub fn drain_sent(&mut self) -> Vec<String> {
        std::mem::take(&mut self.sent)
    }

    /// Number of connection attempts.
    pub fn connects(&self) -> u32 {
        self.connects
    }

    /// Number of transport closes.
    pub fn disconnects(&self) -> u32 {
        self.disconnects
    }
}

/// Snapshot of the lobby model fields that affect the rendered canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LobbyRenderKey {
    screen: LobbyScreen,
    page: LobbyPage,
    connection_focus: ConnectionFocus,
    list_focus: ListFocus,
    create_name: String,
    create_stage_index: usize,
    create_focus: CreateFocus,
    create_editing: bool,
    room_focus: RoomFocus,
    state: LanState,
    blink_on: bool,
}

impl LobbyRenderKey {
    /// Captures the current visible lobby state.
    fn new(screen: LobbyScreen, lobby: &Lobby, state: &LanState, blink_on: bool) -> Self {
        Self {
            screen,
            page: lobby.page,
            connection_focus: lobby.connection_focus,
            list_focus: lobby.list_focus,
            create_name: lobby.create.name.clone(),
            create_stage_index: lobby.create.stage_index,
            create_focus: lobby.create.focus,
            create_editing: lobby.create.editing,
            room_focus: lobby.room_focus,
            state: state.clone(),
            blink_on,
        }
    }
}

/// Baked state of the lobby overlay layer.
#[derive(Resource, Default)]
pub struct LobbyRender {
    last: Option<Option<LobbyRenderKey>>,
    image: Option<Handle<Image>>,
    pending_removal: Option<Handle<Image>>,
}

/// Applies an operation output to transport, audio, store and views.
#[allow(clippy::too_many_arguments)]
fn apply_lan_output(
    out: LanOutput,
    transport: &mut LanTransport,
    audio: &mut AudioManager,
    store: &mut UiStore,
    stage: &mut StageView,
    hud: &mut HudView,
    statistics: &mut StatisticsOverlay,
    pause: &mut PauseOverlay,
) {
    if out.connect {
        transport.connect();
    }
    for frame in out.frames {
        transport.send(frame);
    }
    if out.disconnect {
        transport.disconnect();
    }
    for sound in out.sounds {
        audio.request(sound);
    }
    if out.reset_views {
        reset_lan_views(stage, hud, statistics, pause);
    }
    if let Some(result) = out.result {
        store.record_scores(&result.scores);
        bevy::log::info!(
            stage = %result.stage_name,
            cleared = result.cleared,
            scores = ?result.scores,
            "LAN game result recorded"
        );
    }
}

/// Restores the idle preview and clears LAN battle overlays.
fn reset_lan_views(
    stage: &mut StageView,
    hud: &mut HudView,
    statistics: &mut StatisticsOverlay,
    pause: &mut PauseOverlay,
) {
    mount_preview(stage, hud);
    *statistics = StatisticsOverlay::default();
    *pause = PauseOverlay::default();
}

/// Polls transport events, synchronizes routes and presents the LAN battle.
#[allow(clippy::too_many_arguments)]
fn lan_update_frame(
    mut runtime: NonSendMut<LanRuntime>,
    mut history: ResMut<RouteHistory>,
    mut store: ResMut<UiStore>,
    mut transport: NonSendMut<LanTransport>,
    mut audio: ResMut<AudioManager>,
    time: Res<Time>,
    mut stage: ResMut<StageView>,
    mut hud: ResMut<HudView>,
    mut statistics: ResMut<StatisticsOverlay>,
    mut pause: ResMut<PauseOverlay>,
    seed: Res<BattleSeed>,
) {
    while let Some(event) = transport.poll() {
        let out = match event {
            TransportEvent::Text(text) => runtime.handle_text(&text, &mut history),
            TransportEvent::Closed => runtime.connection_lost(&mut history),
        };
        apply_lan_output(
            out,
            &mut transport,
            &mut audio,
            &mut store,
            &mut stage,
            &mut hud,
            &mut statistics,
            &mut pause,
        );
    }
    let out = runtime.sync_route(&mut history, &store.custom_stages);
    apply_lan_output(
        out,
        &mut transport,
        &mut audio,
        &mut store,
        &mut stage,
        &mut hud,
        &mut statistics,
        &mut pause,
    );
    let now_ms = time.elapsed_secs_f64() * 1000.0;
    let out = runtime.sync_battle_mount(now_ms, &store.bindings, seed.0);
    apply_lan_output(
        out,
        &mut transport,
        &mut audio,
        &mut store,
        &mut stage,
        &mut hud,
        &mut statistics,
        &mut pause,
    );
    let out = runtime.guest_advance_input(now_ms);
    apply_lan_output(
        out,
        &mut transport,
        &mut audio,
        &mut store,
        &mut stage,
        &mut hud,
        &mut statistics,
        &mut pause,
    );
    let out = runtime.present_battle(
        &mut stage,
        &mut hud,
        &mut statistics,
        &mut pause,
        store.hi_score,
        &mut history,
    );
    apply_lan_output(
        out,
        &mut transport,
        &mut audio,
        &mut store,
        &mut stage,
        &mut hud,
        &mut statistics,
        &mut pause,
    );
}

/// Maps keyboard, focus and pointer events to the lobby or LAN battle.
#[allow(clippy::too_many_arguments)]
fn lan_input_events(
    mut runtime: NonSendMut<LanRuntime>,
    mut history: ResMut<RouteHistory>,
    mut transport: NonSendMut<LanTransport>,
    mut audio: ResMut<AudioManager>,
    mut store: ResMut<UiStore>,
    mut stage: ResMut<StageView>,
    mut hud: ResMut<HudView>,
    mut statistics: ResMut<StatisticsOverlay>,
    mut pause: ResMut<PauseOverlay>,
    mut keys: MessageReader<KeyboardInput>,
    mut focus: MessageReader<WindowFocused>,
    mut cursor: MessageReader<CursorMoved>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut pointer: Local<Option<Vec2>>,
) {
    for event in cursor.read() {
        *pointer = Some(event.position / ZOOM_LEVEL);
    }
    let controls = store.bindings.players;
    for event in focus.read() {
        if event.focused || runtime.battle().is_none() {
            continue;
        }
        let out = runtime.battle_background();
        apply_lan_output(
            out,
            &mut transport,
            &mut audio,
            &mut store,
            &mut stage,
            &mut hud,
            &mut statistics,
            &mut pause,
        );
    }
    for event in keys.read() {
        if runtime.battle().is_some() {
            if event.state == ButtonState::Released {
                runtime.battle_apply_key(event.key_code, false);
                continue;
            }
            if event.state != ButtonState::Pressed || event.repeat {
                continue;
            }
            if event.key_code == PhysicalKey::Escape {
                let out = runtime.battle_escape();
                apply_lan_output(
                    out,
                    &mut transport,
                    &mut audio,
                    &mut store,
                    &mut stage,
                    &mut hud,
                    &mut statistics,
                    &mut pause,
                );
                continue;
            }
            if runtime.local_pause_owned() {
                if let Some(key) = pause_menu_key(event.key_code, &controls) {
                    let out = runtime.battle_pause_key(key, &mut history);
                    apply_lan_output(
                        out,
                        &mut transport,
                        &mut audio,
                        &mut store,
                        &mut stage,
                        &mut hud,
                        &mut statistics,
                        &mut pause,
                    );
                }
                continue;
            }
            runtime.battle_apply_key(event.key_code, true);
        } else if runtime.in_lobby() {
            if event.state != ButtonState::Pressed {
                continue;
            }
            if runtime.create_editing() {
                if let Some(name_key) = name_key_from_key(event) {
                    if event.repeat && !matches!(name_key, NameKey::Backspace) {
                        continue;
                    }
                    runtime.create_name_key(name_key);
                }
                continue;
            }
            if event.repeat {
                continue;
            }
            if let Some(menu_key) = pause_menu_key(event.key_code, &controls) {
                let out = runtime.lobby_key(lobby_key_from_menu(menu_key), &mut history);
                apply_lan_output(
                    out,
                    &mut transport,
                    &mut audio,
                    &mut store,
                    &mut stage,
                    &mut hud,
                    &mut statistics,
                    &mut pause,
                );
            }
        }
    }
    if runtime.battle().is_some() && runtime.local_pause_owned() {
        if let Some(position) = *pointer {
            let point = (position.x.round() as i32, position.y.round() as i32);
            let hit = LanPauseItem::ALL
                .iter()
                .enumerate()
                .find_map(|(index, item)| {
                    let (x, y, width, height) = item_hit(index, item.label());
                    ((x..x + width).contains(&point.0) && (y..y + height).contains(&point.1))
                        .then_some(index)
                });
            if let Some(index) = hit {
                runtime.battle_hover(index);
                if mouse.just_pressed(MouseButton::Left) {
                    let out = runtime.battle_pause_item(LanPauseItem::ALL[index], &mut history);
                    apply_lan_output(
                        out,
                        &mut transport,
                        &mut audio,
                        &mut store,
                        &mut stage,
                        &mut hud,
                        &mut statistics,
                        &mut pause,
                    );
                }
            }
        }
    }
}

/// Advances the host simulation by one fixed logic step.
fn step_lan_battle(mut runtime: NonSendMut<LanRuntime>, mut audio: ResMut<AudioManager>) {
    runtime.host_step(&mut *audio);
}

/// Starts the in-process relay host when `BC_RELAY_HOST` is enabled.
pub(crate) fn start_relay_host(mut commands: Commands, existing: Option<Res<RelayHost>>) {
    if existing.is_some() {
        return;
    }
    match RelayHost::from_env() {
        Ok(Some(host)) => {
            if let Some(addr) = host.local_addr() {
                bevy::log::info!(%addr, "LAN relay host started");
            }
            commands.insert_resource(host);
        }
        Ok(None) => {
            commands.insert_resource(RelayHost::default());
        }
        Err(error) => {
            bevy::log::error!(%error, "LAN relay host failed to start");
            commands.insert_resource(RelayHost::default());
        }
    }
}

/// Bakes the lobby overlay layer when the displayed canvas changes.
fn sync_lobby_overlay(
    mut commands: Commands,
    runtime: NonSend<LanRuntime>,
    atlas: Option<Res<SharedAtlas>>,
    mut images: ResMut<Assets<Image>>,
    mut render: ResMut<LobbyRender>,
    layer: Query<Entity, With<LobbyLayer>>,
    time: Res<Time>,
) {
    let Ok(entity) = layer.single() else {
        return;
    };
    if let Some(old) = render.pending_removal.take() {
        images.remove(&old);
    }
    let screen = runtime.screen();
    let blink_on = match screen {
        Some(LobbyScreen::Room) => {
            let elapsed_ms = time.elapsed_secs_f64() * 1000.0;
            ((elapsed_ms / BLINK_PERIOD).floor() as i64).rem_euclid(2) == 0
        }
        _ => true,
    };
    let key = match screen {
        Some(
            screen @ (LobbyScreen::Connection
            | LobbyScreen::List
            | LobbyScreen::Create
            | LobbyScreen::Room),
        ) => Some(LobbyRenderKey::new(
            screen,
            runtime.lobby(),
            runtime.client().state(),
            blink_on,
        )),
        _ => None,
    };
    if key.is_some() && atlas.is_none() {
        return;
    }
    if render.last.as_ref() == Some(&key) {
        return;
    }
    render.last = Some(key.clone());
    match (key, atlas) {
        (Some(key), Some(atlas)) => {
            let canvas = render_lobby_canvas(
                key.screen,
                runtime.lobby(),
                runtime.client().state(),
                runtime.stages(),
                &atlas.0,
                key.blink_on,
            );
            let handle = images.add(image_from_canvas(&canvas));
            render.pending_removal = render.image.replace(handle.clone());
            commands
                .entity(entity)
                .insert((Sprite::from_image(handle), Visibility::Visible));
            bevy::log::debug!(screen = ?key.screen, "lobby overlay baked");
        }
        _ => {
            if let Some(old) = render.image.take() {
                render.pending_removal = Some(old);
            }
            commands.entity(entity).insert(Visibility::Hidden);
            bevy::log::debug!("lobby overlay hidden");
        }
    }
}

/// LAN runtime plugin: ties routes, input, transport, lobby overlay and the
/// host/guest battle adapters to the Bevy schedule.
#[derive(Debug, Clone, Copy, Default)]
pub struct LanRuntimePlugin;

impl Plugin for LanRuntimePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<KeyboardInput>()
            .add_message::<WindowFocused>()
            .add_message::<CursorMoved>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<LobbyRender>()
            .insert_non_send(LanTransport::default())
            .insert_non_send(LanRuntime::new())
            .add_systems(Startup, start_relay_host)
            .add_systems(
                Update,
                (lan_input_events, lan_update_frame)
                    .chain()
                    .in_set(BattleSet::Feed),
            )
            .add_systems(
                Update,
                sync_lobby_overlay
                    .after(BattleSet::Bake)
                    .before(RenderSet::Mount),
            )
            .add_systems(FixedUpdate, step_lan_battle.in_set(BattleSet::Step));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/lan_runtime.rs"]
mod tests;
