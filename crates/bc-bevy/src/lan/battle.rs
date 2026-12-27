//! LAN battle adapter: host and guest runtime bridges to Bevy views.
//!
//! The pure `bc_lan` models own the authoritative host battle, the guest input
//! and render loops, and the pause rule. This module feeds them from Bevy
//! input, translates their snapshots into [`StageView`], [`HudView`],
//! [`StatisticsOverlay`] and [`PauseOverlay`], tracks the pause menu highlight
//! and carries the RON payloads exchanged in LAN frames. It deliberately does
//! not mount itself in the application: the route and session wiring, including
//! executing the `leave room` entry, is the next adapter slice.

use bc_core::entities::explosion::{BIG_TIMELINE, SMALL_TIMELINE};
use bc_core::entities::flicker::TIMELINE as FLICKER_TIMELINE;
use bc_core::entities::{
    Bullet, BulletInit, Explosion, ExplosionKind, Flicker, PowerUp, ScorePopup, Tank,
};
use bc_core::map::ParsedStage;
use bc_core::systems::input::{InputManager, PlayerControls};
use bc_core::types::{AudioPort, Direction, ExplosionShape, Point, SoundName, TankSide};
use bc_lan::frame::{
    BulletFrame, ExplosionFrame, FlickerFrame, FrameMirror, PowerUpFrame, SceneMirror,
    ScorePopupFrame, TankFrame,
};
use bc_lan::{
    pause_ui, GuestInputLoop, GuestPause, GuestRenderLoop, HostBattle, LanPauseItem, LanResult,
    PauseMenuUi, PauseRequest, PauseUi, PeerWire, Role,
};
use bevy::input::keyboard::KeyCode as PhysicalKey;

use crate::input::logical_key;
use crate::render::hud::HudView;
use crate::render::stage::StageView;
use crate::screens::battle::{statistics_view, PauseOverlay, StatisticsOverlay};
use crate::screens::pause::{control_line, MenuKey, PauseMenuView};
use crate::screens::statistics::StatisticsView;

/// Encodes a HUD snapshot as the RON payload of a LAN frame.
pub fn hud_view_to_ron(view: &HudView) -> Result<String, ron::Error> {
    ron::ser::to_string(view)
}

/// Decodes a HUD snapshot from a LAN frame payload.
pub fn hud_view_from_ron(text: &str) -> Result<HudView, ron::error::SpannedError> {
    ron::from_str(text)
}

/// Encodes a statistics snapshot as the RON payload of a LAN frame.
pub fn statistics_view_to_ron(view: &StatisticsView) -> Result<String, ron::Error> {
    ron::ser::to_string(view)
}

/// Decodes a statistics snapshot from a LAN frame payload.
pub fn statistics_view_from_ron(text: &str) -> Result<StatisticsView, ron::error::SpannedError> {
    ron::from_str(text)
}

/// Converts a LAN pause menu into the rendered pause menu view.
pub fn pause_menu_view(menu: &PauseMenuUi) -> PauseMenuView {
    PauseMenuView {
        index: menu.index,
        items: menu.items.clone(),
        legend: vec![control_line(menu.first_player, 0, &menu.control)],
    }
}

/// Converts the pure pause overlay of one role into the Bevy overlay state.
pub fn pause_overlay_from_ui(ui: PauseUi) -> PauseOverlay {
    PauseOverlay {
        menu: ui.menu.as_ref().map(pause_menu_view),
        notice: ui.notice,
    }
}

/// Builds the pause overlay of a LAN role with a highlighted menu index.
pub fn lan_pause_overlay_at(
    role: Role,
    paused_by: Option<Role>,
    control: PlayerControls,
    index: usize,
) -> PauseOverlay {
    let mut overlay = pause_overlay_from_ui(pause_ui(role, paused_by, control));
    if let Some(menu) = overlay.menu.as_mut() {
        menu.index = index.min(menu.items.len().saturating_sub(1));
    }
    overlay
}

/// Builds the pause overlay of a LAN role from the current pause owner.
pub fn lan_pause_overlay(
    role: Role,
    paused_by: Option<Role>,
    control: PlayerControls,
) -> PauseOverlay {
    lan_pause_overlay_at(role, paused_by, control, 0)
}

/// Applies one pause menu key to a highlighted item index.
///
/// Up and down move with wrap-around, confirm returns the highlighted index
/// and the remaining keys are ignored.
fn pause_menu_key(index: &mut usize, len: usize, key: MenuKey) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match key {
        MenuKey::Up => {
            *index = (*index + len - 1) % len;
            None
        }
        MenuKey::Down => {
            *index = (*index + 1) % len;
            None
        }
        MenuKey::Confirm => Some((*index).min(len - 1)),
        MenuKey::Left | MenuKey::Right | MenuKey::Back => None,
    }
}

/// Result of presenting one host frame.
#[derive(Debug, Default)]
pub struct HostUpdate {
    /// Frame to broadcast, if the simulation advanced since the last one.
    pub frame: Option<bc_lan::FrameMessage>,
    /// One-shot end-of-game result, once the session ended.
    pub result: Option<LanResult>,
}

/// Host-side battle adapter around the authoritative [`HostBattle`].
pub struct HostBattleRuntime {
    battle: HostBattle,
    control: PlayerControls,
    mounted_scene: Option<u32>,
    pause_index: usize,
}

impl HostBattleRuntime {
    /// Creates a host battle for a room stage and local player-1 bindings.
    pub fn new(
        stages: Vec<ParsedStage>,
        stage_name: &str,
        control: PlayerControls,
        seed: u32,
    ) -> Self {
        Self {
            battle: HostBattle::new(stages, stage_name, control, seed),
            control,
            mounted_scene: None,
            pause_index: 0,
        }
    }

    /// Read access to the pure host battle model.
    pub fn battle(&self) -> &HostBattle {
        &self.battle
    }

    /// Mutable access to the pure host battle model for tests and adapters.
    pub fn battle_mut(&mut self) -> &mut HostBattle {
        &mut self.battle
    }

    /// Local player-1 bindings of the host.
    pub fn control(&self) -> PlayerControls {
        self.control
    }

    /// Feeds one local physical key into the host input manager.
    ///
    /// Returns false for a key the keyboard adapter does not map.
    pub fn apply_key(&mut self, physical: PhysicalKey, pressed: bool) -> bool {
        let Some(code) = logical_key(physical) else {
            return false;
        };
        let manager = self.battle.input_mut().manager_mut();
        if pressed {
            manager.key_down(code);
        } else {
            manager.key_up(code);
        }
        true
    }

    /// Handles one guest message; input is applied immediately and a pause
    /// request returns the `paused` notification when the owner changed.
    pub fn handle_peer(&mut self, peer: &PeerWire) -> Option<PeerWire> {
        let was_owner = self.battle.pause_owner();
        let reply = self.battle.handle_peer(peer);
        if self.battle.pause_owner() != was_owner || self.battle.pause_owner() != Some(Role::Host) {
            self.pause_index = 0;
        }
        reply
    }

    /// Applies a host pause request through the ownership rule.
    pub fn request_pause(&mut self, request: PauseRequest) -> Option<PeerWire> {
        let was_owner = self.battle.pause_owner();
        let reply = self.battle.request_pause(request);
        if self.battle.pause_owner() != was_owner || self.battle.pause_owner() != Some(Role::Host) {
            self.pause_index = 0;
        }
        reply
    }

    /// Applies a pause menu key while the host owns the pause.
    ///
    /// Up and down move the highlight with wrap-around and confirm returns the
    /// highlighted item; other keys and a hidden menu return `None`.
    pub fn pause_key(&mut self, key: MenuKey) -> Option<LanPauseItem> {
        if self.battle.pause_owner() != Some(Role::Host) {
            return None;
        }
        let index = pause_menu_key(&mut self.pause_index, LanPauseItem::ALL.len(), key)?;
        Some(LanPauseItem::ALL[index])
    }

    /// Highlights a pause menu entry directly, e.g. on mouse hover.
    pub fn pause_hover(&mut self, index: usize) {
        if self.battle.pause_owner() == Some(Role::Host) && index < LanPauseItem::ALL.len() {
            self.pause_index = index;
        }
    }

    /// Escape toggle request; returns the `paused` notification when the
    /// owner changed.
    pub fn toggle_pause(&mut self) -> Option<PeerWire> {
        self.request_pause(PauseRequest::Toggle)
    }

    /// Window-hidden request; always asks to pause.
    pub fn background_pause(&mut self) -> Option<PeerWire> {
        self.request_pause(PauseRequest::Background)
    }

    /// Advances the authoritative simulation by one fixed logic step.
    pub fn step(&mut self, audio: &mut dyn AudioPort) {
        self.battle.step(audio);
    }

    /// Current pause overlay of the host role.
    pub fn pause_overlay(&self) -> PauseOverlay {
        lan_pause_overlay_at(
            Role::Host,
            self.battle.pause_owner(),
            self.control,
            self.pause_index,
        )
    }

    /// Mirrors the authoritative session scene into the renderer stage view.
    pub fn sync_scene(&mut self, stage: &mut StageView) {
        let Some(scene) = self.battle.session().scene.as_ref() else {
            return;
        };
        if self.mounted_scene != Some(scene.stage_number) {
            stage.set_stage(scene.world.terrain.clone());
            self.mounted_scene = Some(scene.stage_number);
            bevy::log::debug!(stage = scene.stage_number, "LAN host scene mounted");
        }
        let Some(snapshot) = stage.snapshot.as_mut() else {
            return;
        };
        snapshot.map = scene.world.terrain.clone();
        snapshot.time = scene.time;
        snapshot.tanks = scene.world.tanks.clone();
        snapshot.bullets = scene.world.bullets.clone();
        snapshot.explosions = scene.world.explosions.clone();
        snapshot.power_ups = scene.world.power_ups.clone();
        snapshot.score_popups = scene.world.score_popups.clone();
        snapshot.flickers = scene.flickers();
    }

    /// Mirrors local views, encodes the broadcast payloads and returns the
    /// frame to send plus the one-shot end result.
    pub fn present(
        &mut self,
        stage: &mut StageView,
        hud: &mut HudView,
        statistics: &mut StatisticsOverlay,
        pause: &mut PauseOverlay,
        hi_score: u32,
    ) -> HostUpdate {
        self.sync_scene(stage);
        let next_hud = HudView::from_session(self.battle.session());
        if *hud != next_hud {
            *hud = next_hud;
        }
        let next_statistics = statistics_view(self.battle.session(), hi_score);
        if statistics.view != next_statistics {
            statistics.view = next_statistics;
        }
        *pause = self.pause_overlay();

        let hud_text = match hud_view_to_ron(hud) {
            Ok(text) => text,
            Err(error) => {
                bevy::log::error!(%error, "LAN host HUD view failed to encode");
                return HostUpdate {
                    frame: None,
                    result: self.battle.take_result(),
                };
            }
        };
        let statistics_text = match statistics.view.as_ref() {
            None => None,
            Some(view) => match statistics_view_to_ron(view) {
                Ok(text) => Some(text),
                Err(error) => {
                    bevy::log::error!(%error, "LAN host statistics failed to encode");
                    return HostUpdate {
                        frame: None,
                        result: self.battle.take_result(),
                    };
                }
            },
        };
        let frame = self.battle.render(&hud_text, statistics_text.as_deref());
        let result = self.battle.take_result();
        HostUpdate { frame, result }
    }
}

/// Result of one guest presentation iteration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuestUpdate {
    /// Whether the renderer consumed a changed mirror frame.
    pub scene_rendered: bool,
    /// Sounds drained from the mirror in playback order.
    pub sounds: Vec<SoundName>,
}

/// Guest-side battle adapter around the input loop, render loop and pause
/// mirror.
pub struct GuestBattleRuntime {
    control: PlayerControls,
    input: InputManager,
    input_loop: GuestInputLoop,
    render_loop: GuestRenderLoop,
    pause: GuestPause,
    mounted_scene: Option<u32>,
    pause_index: usize,
}

impl GuestBattleRuntime {
    /// Creates a guest runtime for the local player-1 bindings.
    pub fn new(control: PlayerControls) -> Self {
        Self {
            control,
            input: InputManager::new(&[control]),
            input_loop: GuestInputLoop::new(),
            render_loop: GuestRenderLoop::new(),
            pause: GuestPause::default(),
            mounted_scene: None,
            pause_index: 0,
        }
    }

    /// Local player-1 bindings of the guest.
    pub fn control(&self) -> PlayerControls {
        self.control
    }

    /// Current pause owner mirrored from the host.
    pub fn paused_by(&self) -> Option<Role> {
        self.pause.owner()
    }

    /// Whether the host paused the battle.
    pub fn paused(&self) -> bool {
        self.pause.paused()
    }

    /// Whether the fixed-step input loop is running.
    pub fn input_running(&self) -> bool {
        self.input_loop.is_running()
    }

    /// Starts the fixed-step input loop at `now_ms`.
    pub fn start(&mut self, now_ms: f64) {
        self.input_loop.start(now_ms);
    }

    /// Stops the fixed-step input loop.
    pub fn stop(&mut self) {
        self.input_loop.stop();
    }

    /// Feeds one local physical key into the guest input manager.
    ///
    /// Returns false for a key the keyboard adapter does not map.
    pub fn apply_key(&mut self, physical: PhysicalKey, pressed: bool) -> bool {
        let Some(code) = logical_key(physical) else {
            return false;
        };
        if pressed {
            self.input.key_down(code);
        } else {
            self.input.key_up(code);
        }
        true
    }

    /// Applies one host pause notification.
    ///
    /// Returns true when the caller should play the pause sound; held keys are
    /// released on every notification.
    pub fn handle_peer(&mut self, peer: &PeerWire) -> bool {
        if peer.t != "paused" {
            return false;
        }
        let was_owner = self.pause.owner();
        let by = peer.paused_by();
        let release = self.pause.notified(by);
        if release {
            self.input.release_all();
        }
        if self.pause.owner() != was_owner || self.pause.owner() != Some(Role::Guest) {
            self.pause_index = 0;
        }
        true
    }

    /// Applies a pause menu key while the guest owns the pause.
    ///
    /// Up and down move the highlight with wrap-around and confirm returns the
    /// highlighted item; other keys and a hidden menu return `None`.
    pub fn pause_key(&mut self, key: MenuKey) -> Option<LanPauseItem> {
        if self.pause.owner() != Some(Role::Guest) {
            return None;
        }
        let index = pause_menu_key(&mut self.pause_index, LanPauseItem::ALL.len(), key)?;
        Some(LanPauseItem::ALL[index])
    }

    /// Highlights a pause menu entry directly, e.g. on mouse hover.
    pub fn pause_hover(&mut self, index: usize) {
        if self.pause.owner() == Some(Role::Guest) && index < LanPauseItem::ALL.len() {
            self.pause_index = index;
        }
    }

    /// Escape pause request, asking for the opposite of the mirrored state.
    pub fn toggle_pause(&self) -> PeerWire {
        PeerWire::pause(self.pause.request_toggle())
    }

    /// Window-hidden pause request, always asking to pause.
    pub fn background_pause(&self) -> PeerWire {
        PeerWire::pause(self.pause.request_background())
    }

    /// Advances the guest input loop to `now_ms` and returns one `i` message
    /// per drained step while unpaused.
    pub fn advance_input(&mut self, now_ms: f64) -> Vec<PeerWire> {
        self.input_loop
            .advance(now_ms, self.pause.paused(), &mut self.input, &self.control)
            .into_iter()
            .map(PeerWire::input)
            .collect()
    }

    /// Current pause overlay of the guest role.
    pub fn pause_overlay(&self) -> PauseOverlay {
        lan_pause_overlay_at(
            Role::Guest,
            self.pause.owner(),
            self.control,
            self.pause_index,
        )
    }

    /// Mirrors the reconstructed scene into the renderer stage view.
    pub fn sync_scene(&mut self, stage: &mut StageView, mirror: &SceneMirror) {
        let Some(map) = &mirror.map else {
            return;
        };
        if self.mounted_scene != Some(mirror.id) {
            stage.set_stage(map.clone());
            self.mounted_scene = Some(mirror.id);
            bevy::log::debug!(scene = mirror.id, "LAN guest scene mounted");
        }
        let Some(snapshot) = stage.snapshot.as_mut() else {
            return;
        };
        snapshot.map = map.clone();
        snapshot.time = mirror.time;
        snapshot.tanks = mirror.tanks.iter().map(TankFrame::to_tank).collect();
        snapshot.bullets = mirror.bullets.iter().map(bullet_from_frame).collect();
        snapshot.explosions = mirror.explosions.iter().map(explosion_from_frame).collect();
        snapshot.power_ups = mirror.power_ups.iter().map(power_up_from_frame).collect();
        snapshot.flickers = mirror.flickers.iter().map(flicker_from_frame).collect();
        snapshot.score_popups = mirror
            .score_popups
            .iter()
            .map(score_popup_from_frame)
            .collect();
    }

    /// Consumes the latest mirror frame, updates local views and returns the
    /// sounds to play.
    pub fn present(
        &mut self,
        mirror: &mut FrameMirror,
        stage: &mut StageView,
        hud: &mut HudView,
        statistics: &mut StatisticsOverlay,
        pause: &mut PauseOverlay,
        renderer_ready: bool,
    ) -> GuestUpdate {
        let update = self.render_loop.frame(mirror, renderer_ready);
        if update.scene_rendered {
            self.sync_scene(stage, &mirror.scene);
        }
        if let Some(text) = &update.view {
            match hud_view_from_ron(text) {
                Ok(view) => *hud = view,
                Err(error) => {
                    bevy::log::warn!(%error, "LAN guest HUD view dropped");
                }
            }
        }
        if let Some(change) = &update.statistics {
            match change {
                Some(text) => match statistics_view_from_ron(text) {
                    Ok(view) => statistics.view = Some(view),
                    Err(error) => {
                        bevy::log::warn!(%error, "LAN guest statistics dropped");
                    }
                },
                None => statistics.view = None,
            }
        }
        *pause = self.pause_overlay();
        GuestUpdate {
            scene_rendered: update.scene_rendered,
            sounds: update.sounds,
        }
    }
}

/// Start of a timeline segment matching a shape, or `None` if absent.
fn timeline_start<T: PartialEq>(timeline: &[(T, f64)], target: &T) -> Option<f64> {
    let mut start = 0.0;
    for (shape, duration) in timeline {
        if shape == target {
            return Some(start);
        }
        start += duration;
    }
    None
}

/// Rebuilds a renderer bullet from a frame.
fn bullet_from_frame(frame: &BulletFrame) -> Bullet {
    Bullet::new(
        frame.id,
        BulletInit {
            side: TankSide::Player,
            tank_id: 0,
            direction: Direction::Up,
            speed: 0.0,
            power: 0,
            x: frame.x,
            y: frame.y,
        },
    )
}

/// Rebuilds a renderer explosion from a frame shape.
fn explosion_from_frame(frame: &ExplosionFrame) -> Explosion {
    let (kind, timeline): (ExplosionKind, &[(ExplosionShape, f64)]) = match frame.shape {
        ExplosionShape::Big0 | ExplosionShape::Big1 => (ExplosionKind::Big, &BIG_TIMELINE),
        _ => (ExplosionKind::Small, &SMALL_TIMELINE),
    };
    let start = timeline_start(timeline, &frame.shape).unwrap_or(0.0);
    let mut explosion = Explosion::new(
        frame.id,
        Point {
            x: frame.cx,
            y: frame.cy,
        },
        kind,
    );
    explosion.advance(start);
    debug_assert_eq!(explosion.shape(), frame.shape);
    explosion
}

/// Rebuilds a renderer power-up from a frame.
fn power_up_from_frame(frame: &PowerUpFrame) -> PowerUp {
    let mut power_up = PowerUp::new(frame.id, frame.name, frame.x, frame.y);
    power_up.visible = frame.visible;
    power_up
}

/// Rebuilds a renderer spawn star from a frame shape.
fn flicker_from_frame(frame: &FlickerFrame) -> Flicker {
    let tank = Tank::new(frame.id, TankSide::Player, frame.x, frame.y);
    let mut flicker = Flicker::new(frame.id, tank);
    let start = timeline_start(&FLICKER_TIMELINE, &frame.shape).unwrap_or(0.0);
    flicker.advance(start);
    debug_assert_eq!(flicker.shape(), frame.shape);
    flicker
}

/// Rebuilds a renderer score popup from a frame visibility flag.
fn score_popup_from_frame(frame: &ScorePopupFrame) -> ScorePopup {
    let delay = if frame.visible { 0.0 } else { 1.0 };
    ScorePopup::new(frame.id, frame.score, frame.x, frame.y, delay)
}

#[cfg(test)]
#[path = "../../tests/unit/lan_battle.rs"]
mod tests;
