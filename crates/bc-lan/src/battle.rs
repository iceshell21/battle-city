//! LAN battle runtime models: host setup and broadcast, guest input and render
//! loops, and the per-role pause overlay.
//!
//! The host owns the only simulation, while the guest runs no engine at all:
//! it samples its local player-1 input on a fixed accumulator and renders the
//! latest mirrored snapshot. The models here are transport and presentation
//! agnostic; window loops, renderers and audio devices are wired by the adapter.

use bc_core::constants::{frame, PLAYER1_SPAWN, PLAYER2_SPAWN};
use bc_core::game_loop::MAX_FRAME_DELTA_MS;
use bc_core::map::ParsedStage;
use bc_core::rng::SeededRng;
use bc_core::session::{GameSession, PlayerConfig, SessionOptions, SessionPhase};
use bc_core::systems::input::{InputManager, InputState, PlayerControls};
use bc_core::types::{AudioPort, SoundName, TankColor};

use crate::client::PeerWire;
use crate::frame::{FrameMessage, FrameMirror, SceneEncoder};
use crate::input::{decode_input, encode_input, sample_input, HostInput, REMOTE_CONTROL};
use crate::pause::{HostPause, PauseRequest};
use crate::protocol::{LanResult, Role};

/// Fixed logic step of the LAN battle, in milliseconds.
pub const STEP_MS: f64 = frame(1);

/// Start-time configurations of a LAN host battle.
///
/// Player 1 is the local keyboard with the yellow palette and player-1 spawn;
/// player 2 is driven by relayed guest input through the synthetic remote
/// controls, with the green palette and player-2 spawn.
pub fn host_players(local_control: PlayerControls) -> [PlayerConfig; 2] {
    [
        PlayerConfig {
            control: local_control,
            color: TankColor::Yellow,
            spawn_pos: PLAYER1_SPAWN,
        },
        PlayerConfig {
            control: REMOTE_CONTROL,
            color: TankColor::Green,
            spawn_pos: PLAYER2_SPAWN,
        },
    ]
}

/// Index of the room's starting stage in the catalog.
///
/// The first stage whose name equals `stage_name` wins; an unknown name falls
/// back to the first catalog entry.
pub fn host_start_stage(stages: &[ParsedStage], stage_name: &str) -> usize {
    match stages.iter().position(|stage| stage.name == stage_name) {
        Some(index) => index,
        None => {
            tracing::debug!(
                stage = %stage_name,
                "LAN room stage not found, starting at the first stage"
            );
            0
        }
    }
}

/// Audio port that forwards each sound to the local device and records it for
/// the next broadcast frame.
struct HostAudio<'a> {
    output: &'a mut dyn AudioPort,
    recorded: &'a mut Vec<SoundName>,
}

impl AudioPort for HostAudio<'_> {
    fn play(&mut self, name: SoundName) {
        self.output.play(name);
        self.recorded.push(name);
        tracing::trace!(?name, "LAN host audio played and queued");
    }
}

/// Host-side battle runtime: the authoritative session, host input, pause
/// pipeline, scene encoder and pending broadcast payload.
pub struct HostBattle {
    session: GameSession,
    input: HostInput,
    pause: HostPause,
    encoder: SceneEncoder,
    last_tick: Option<u64>,
    last_view: Option<String>,
    last_statistics: Option<String>,
    pending_view: Option<String>,
    pending_statistics: Option<Option<String>>,
    sounds: Vec<SoundName>,
    ended: bool,
    result: Option<LanResult>,
}

impl HostBattle {
    /// Creates a two-player host battle for a room stage.
    ///
    /// The session uses `autopilot: false` and the supplied deterministic seed
    /// in place of `Math.random`. The initial broadcast tick sentinel means
    /// one frame may be broadcast before the first logic step.
    pub fn new(
        stages: Vec<ParsedStage>,
        stage_name: &str,
        local_control: PlayerControls,
        seed: u32,
    ) -> Self {
        let stage_index = host_start_stage(&stages, stage_name);
        let players = Vec::from(host_players(local_control));
        let session = GameSession::new(
            stages,
            players,
            stage_index,
            SessionOptions::new(false, SeededRng::new(seed)),
        );
        let input = HostInput::new(&[local_control, REMOTE_CONTROL]);
        tracing::debug!(
            stage_index,
            stage = %stage_name,
            seed,
            stages = session.stages.len(),
            "LAN host battle created"
        );
        Self {
            session,
            input,
            pause: HostPause::default(),
            encoder: SceneEncoder::new(),
            last_tick: None,
            last_view: None,
            last_statistics: None,
            pending_view: None,
            pending_statistics: None,
            sounds: Vec::new(),
            ended: false,
            result: None,
        }
    }

    /// Read access to the authoritative session.
    pub fn session(&self) -> &GameSession {
        &self.session
    }

    /// Mutable access to the session for the adapter and tests.
    pub fn session_mut(&mut self) -> &mut GameSession {
        &mut self.session
    }

    /// Read access to the host input manager and tick counter.
    pub fn input(&self) -> &HostInput {
        &self.input
    }

    /// Mutable access to the host input manager.
    pub fn input_mut(&mut self) -> &mut HostInput {
        &mut self.input
    }

    /// Read access to the pause pipeline.
    pub fn pause(&self) -> &HostPause {
        &self.pause
    }

    /// Current pause owner, `None` while running.
    pub fn pause_owner(&self) -> Option<Role> {
        self.pause.owner()
    }

    /// Whether the host simulation is frozen by a pause.
    pub fn paused(&self) -> bool {
        self.pause.paused()
    }

    /// Whether the end of the game was already reported.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// Handles one peer message of the guest.
    ///
    /// `i` decodes and reconciles remote input immediately; `pause` feeds the
    /// guest pause pipeline and returns the `paused` broadcast when the owner
    /// changed. Other message kinds produce no output.
    pub fn handle_peer(&mut self, peer: &PeerWire) -> Option<PeerWire> {
        match peer.t.as_str() {
            "i" => {
                if let Some(bits) = peer.b {
                    let sample = decode_input(bits);
                    self.input.apply_remote(&sample);
                } else {
                    tracing::debug!("LAN input message without encoded sample");
                }
                None
            }
            "pause" => {
                let paused = peer.paused?;
                self.request_pause(PauseRequest::Guest(paused))
            }
            _ => None,
        }
    }

    /// Applies a pause request through the ownership rule.
    ///
    /// Returns the `paused` notification when the owner changed; a resume
    /// releases every held key. The caller plays the local pause sound.
    pub fn request_pause(&mut self, request: PauseRequest) -> Option<PeerWire> {
        let next = self.pause.request(request)?;
        let resumed = next.is_none();
        if resumed {
            self.input.manager_mut().release_all();
        }
        tracing::debug!(?request, owner = ?next, resumed, "LAN host pause changed");
        Some(PeerWire::paused(next))
    }

    /// Advances the host simulation by one fixed logic step.
    ///
    /// Steps are skipped while paused so the tick counter stays frozen. Each
    /// sound is forwarded to `audio` and recorded for the next broadcast.
    pub fn step(&mut self, audio: &mut dyn AudioPort) {
        if self.pause.paused() {
            tracing::trace!("LAN host step skipped while paused");
            return;
        }
        {
            let mut port = HostAudio {
                output: audio,
                recorded: &mut self.sounds,
            };
            self.session.step(STEP_MS, self.input.manager(), &mut port);
        }
        self.input.end_tick();
        self.check_end();
        tracing::trace!(ticks = self.input.ticks(), "LAN host step advanced");
    }

    /// Records a changed overlay view as pending for the next broadcast.
    pub fn observe_view(&mut self, view: &str) {
        if self.last_view.as_deref() == Some(view) {
            return;
        }
        self.last_view = Some(view.to_owned());
        self.pending_view = Some(view.to_owned());
        tracing::trace!(view, "LAN host view changed");
    }

    /// Records a changed statistics snapshot as pending for the next broadcast.
    ///
    /// `None` is a pending clear only after a previous non-empty snapshot; the
    /// initial absent statistics state does not queue a change.
    pub fn observe_statistics(&mut self, statistics: Option<&str>) {
        let current = statistics.map(str::to_owned);
        if self.last_statistics == current {
            return;
        }
        self.last_statistics = current.clone();
        self.pending_statistics = Some(current);
        tracing::trace!(?statistics, "LAN host statistics changed");
    }

    /// Observes the current overlays and broadcasts one frame when the
    /// simulation advanced since the previous broadcast.
    pub fn render(&mut self, view: &str, statistics: Option<&str>) -> Option<FrameMessage> {
        self.observe_view(view);
        self.observe_statistics(statistics);
        self.broadcast()
    }

    /// Builds the broadcast frame for the current presentation frame.
    ///
    /// Returns `None` when `HostInput::ticks` did not change since the last
    /// broadcast (including while paused and on repeated high-refresh frames).
    /// Pending overlay values are cleared only after a frame is built.
    pub fn broadcast(&mut self) -> Option<FrameMessage> {
        let tick = self.input.ticks();
        if self.last_tick == Some(tick) {
            return None;
        }
        self.last_tick = Some(tick);
        let message = FrameMessage {
            scene: self.encoder.encode(self.session.scene.as_ref()),
            view: self.pending_view.take(),
            statistics: self.pending_statistics.take(),
            sounds: std::mem::take(&mut self.sounds),
        };
        tracing::debug!(
            tick,
            has_scene = message.scene.is_some(),
            has_view = message.view.is_some(),
            has_statistics = message.statistics.is_some(),
            sounds = message.sounds.len(),
            "LAN host frame broadcast"
        );
        Some(message)
    }

    /// Takes the end-of-game result once, when the session reached `Ended`.
    ///
    /// Detecting the end sets the pause pipeline's ended flag so further pause
    /// requests and guest pause messages are ignored.
    pub fn take_result(&mut self) -> Option<LanResult> {
        self.check_end();
        self.result.take()
    }

    /// Detects the ended phase once and records the result.
    fn check_end(&mut self) {
        if self.ended || self.session.phase() != SessionPhase::Ended {
            return;
        }
        self.ended = true;
        self.pause.set_ended(true);
        let result = LanResult {
            stage_name: self
                .session
                .stage()
                .map(|stage| stage.name.clone())
                .unwrap_or_default(),
            scores: self.session.scores(),
            cleared: self.session.cleared,
        };
        tracing::debug!(
            stage = %result.stage_name,
            cleared = result.cleared,
            scores = ?result.scores,
            "LAN host battle ended"
        );
        self.result = Some(result);
    }
}

/// Guest fixed-step input loop.
///
/// It mirrors the presentation loop accumulator: a 60 Hz clock independent of
/// the host, real-time deltas clamped to 250 ms, one encoded sample per
/// accumulated step while unpaused, and `end_tick` on every drained step even
/// while paused.
#[derive(Debug, Default)]
pub struct GuestInputLoop {
    running: bool,
    last_time_ms: f64,
    accumulator_ms: f64,
}

impl GuestInputLoop {
    /// Creates a stopped loop with an empty accumulator.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts the loop at `now_ms`; idempotent while running.
    pub fn start(&mut self, now_ms: f64) {
        if self.running {
            return;
        }
        self.running = true;
        self.last_time_ms = now_ms;
        self.accumulator_ms = 0.0;
        tracing::debug!(now_ms, "LAN guest input loop started");
    }

    /// Stops the loop; later advances produce no samples.
    pub fn stop(&mut self) {
        if !self.running {
            return;
        }
        self.running = false;
        tracing::debug!("LAN guest input loop stopped");
    }

    /// Whether the loop is running.
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Advances the loop to `now_ms` and returns the encoded input bytes for
    /// each drained logic step while unpaused.
    ///
    /// The caller sends one `i` message per returned byte. While paused the
    /// accumulator still drains steps and calls `end_tick`, but emits nothing.
    pub fn advance(
        &mut self,
        now_ms: f64,
        paused: bool,
        input: &mut InputManager,
        control: &PlayerControls,
    ) -> Vec<u8> {
        if !self.running {
            return Vec::new();
        }
        let mut delta = now_ms - self.last_time_ms;
        self.last_time_ms = now_ms;
        if delta > MAX_FRAME_DELTA_MS {
            tracing::debug!(delta, "clamping LAN guest frame delta");
            delta = MAX_FRAME_DELTA_MS;
        }
        self.accumulator_ms += delta;
        let mut samples = Vec::new();
        while self.accumulator_ms >= STEP_MS {
            if !paused {
                let sample = sample_input(input, control);
                let bits = encode_input(&sample);
                samples.push(bits);
                tracing::trace!(bits, ?sample, "LAN guest input sampled");
            }
            input.end_tick();
            self.accumulator_ms -= STEP_MS;
        }
        samples
    }
}

/// Update produced by one guest render-loop iteration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuestRenderUpdate {
    /// Whether the renderer must sync the latest mirrored scene.
    pub scene_rendered: bool,
    /// Sounds drained from the mirror in playback order.
    pub sounds: Vec<SoundName>,
    /// New overlay view, `None` when unchanged.
    pub view: Option<String>,
    /// New statistics page: outer `None` unchanged, `Some(None)` clears,
    /// `Some(Some(page))` replaces.
    pub statistics: Option<Option<String>>,
}

/// Guest presentation-loop model: consumes the latest frame mirror without
/// running any simulation.
#[derive(Debug)]
pub struct GuestRenderLoop {
    rendered_frames: i64,
    view: Option<String>,
    statistics: Option<String>,
}

impl Default for GuestRenderLoop {
    fn default() -> Self {
        Self {
            rendered_frames: -1,
            view: None,
            statistics: None,
        }
    }
}

impl GuestRenderLoop {
    /// Creates a render loop that has not rendered yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Last mirror frame counter consumed by the renderer, `-1` initially.
    pub fn rendered_frames(&self) -> i64 {
        self.rendered_frames
    }

    /// Current overlay view applied from the mirror.
    pub fn view(&self) -> Option<&str> {
        self.view.as_deref()
    }

    /// Current statistics page applied from the mirror.
    pub fn statistics(&self) -> Option<&str> {
        self.statistics.as_deref()
    }

    /// Runs one guest render-loop iteration against the latest mirror.
    ///
    /// The first call renders once even at zero frames. While `renderer_ready`
    /// is false the frame counter is left untouched so frames arriving during
    /// renderer initialization render on the first ready iteration. Sounds are
    /// drained each iteration, and overlay values update only on change.
    pub fn frame(&mut self, mirror: &mut FrameMirror, renderer_ready: bool) -> GuestRenderUpdate {
        let mut update = GuestRenderUpdate::default();
        let frames = i64::try_from(mirror.frames).unwrap_or(i64::MAX);
        if renderer_ready && frames != self.rendered_frames {
            self.rendered_frames = frames;
            update.scene_rendered = true;
            tracing::trace!(frames, "LAN guest renderer consumes mirror");
        } else if !renderer_ready {
            tracing::trace!(frames, "LAN guest renderer not ready, mirror retained");
        }
        if !mirror.sounds.is_empty() {
            update.sounds = std::mem::take(&mut mirror.sounds);
            tracing::trace!(sounds = update.sounds.len(), "LAN guest sounds drained");
        }
        if let Some(view) = &mirror.view {
            if self.view.as_deref() != Some(view.as_str()) {
                let view = view.clone();
                self.view = Some(view.clone());
                update.view = Some(view);
                tracing::trace!("LAN guest view updated");
            }
        }
        if self.statistics != mirror.statistics {
            self.statistics = mirror.statistics.clone();
            update.statistics = Some(self.statistics.clone());
            tracing::trace!("LAN guest statistics updated");
        }
        update
    }
}

/// One item of the LAN pause menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanPauseItem {
    /// Resume the battle.
    Resume,
    /// Leave the room.
    LeaveRoom,
}

impl LanPauseItem {
    /// Every item in display order.
    pub const ALL: [Self; 2] = [Self::Resume, Self::LeaveRoom];

    /// Label shown in the menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Resume => "resume",
            Self::LeaveRoom => "leave room",
        }
    }
}

/// Everything the pause menu needs to draw for the local role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PauseMenuUi {
    /// Index of the highlighted item.
    pub index: usize,
    /// Item labels in display order.
    pub items: Vec<&'static str>,
    /// Local player-1 bindings used for the legend.
    pub control: PlayerControls,
    /// Player index of the local controls: 0 host, 1 guest.
    pub first_player: usize,
}

/// Pause overlay of one LAN battle role.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PauseUi {
    /// Menu shown only to the pause owner.
    pub menu: Option<PauseMenuUi>,
    /// Notice shown to the other role while paused.
    pub notice: Option<String>,
    /// Whether the overlay waits for a key; always false in LAN battles.
    pub awaiting_key: bool,
}

/// Builds the per-role pause overlay for the current pause owner.
///
/// The owner receives the two-item menu (`resume`, `leave room`) with the
/// local player-1 controls and the host/guest player index. The other role
/// receives the owner's pause notice. Neither mode awaits a key press.
pub fn pause_ui(role: Role, paused_by: Option<Role>, control: PlayerControls) -> PauseUi {
    let Some(owner) = paused_by else {
        return PauseUi::default();
    };
    if owner == role {
        PauseMenuUi {
            index: 0,
            items: LanPauseItem::ALL
                .iter()
                .map(|item| (*item).label())
                .collect(),
            control,
            first_player: match role {
                Role::Host => 0,
                Role::Guest => 1,
            },
        }
        .into_ui()
    } else {
        let numeral = match owner {
            Role::Host => "Ⅰp",
            Role::Guest => "Ⅱp",
        };
        PauseUi {
            menu: None,
            notice: Some(format!("{numeral} paused")),
            awaiting_key: false,
        }
    }
}

impl PauseMenuUi {
    /// Wraps the menu in a non-key-waiting overlay.
    fn into_ui(self) -> PauseUi {
        PauseUi {
            menu: Some(self),
            notice: None,
            awaiting_key: false,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/battle.rs"]
mod tests;
