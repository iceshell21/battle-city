//! Battle HUD and battlefield text overlays.
//!
//! The HUD is a screen-space overlay above the battlefield: the right-hand
//! column with the remaining enemies and player lives, plus the GAME OVER text,
//! the stage-enter curtain, the press-any-key prompt and the borrow-life hints.
//! Everything is baked onto one 256x240 transparent canvas with the pixel font.

use std::collections::BTreeMap;

use bc_core::constants::{BLOCK_SIZE, PLAYER1_SPAWN, PLAYER2_SPAWN};
use bc_core::session::{GameSession, Pilot, SessionPhase};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::atlas::image_from_canvas;
use super::draw::PixelCanvas;
use super::text::{draw_text, draw_text_half};
use super::ui::BlinkClock;

/// Logical screen size of the overlay.
const SCREEN: (u32, u32) = (256, 240);
/// Battlefield origin on the screen.
const FIELD_ORIGIN: i32 = 16;
/// Battlefield side length.
const FIELD_SIZE: i32 = 208;
/// One block (16 px).
const BLOCK: i32 = BLOCK_SIZE as i32;
/// HUD content origin: right column, 1.5 blocks in.
const HUD_ORIGIN: (i32, i32) = (FIELD_SIZE + BLOCK + BLOCK / 2, BLOCK + BLOCK / 2);
/// Gray NES frame color.
const GRAY: Color = Color::srgb_u8(0x75, 0x75, 0x75);
/// Z of the HUD overlay, above every battlefield layer.
pub const HUD_Z: f32 = 10.0;

/// Marker of the screen-space HUD overlay sprite.
#[derive(Component, Debug, Clone, Copy)]
pub struct HudLayer;

/// Marker of the statistics overlay sprite, below the HUD.
#[derive(Component, Debug, Clone, Copy)]
pub struct StatisticsLayer;

/// Marker of the pause overlay sprite, above the HUD.
#[derive(Component, Debug, Clone, Copy)]
pub struct PauseLayer;

/// Marker of the full-screen lobby overlay sprite.
#[derive(Component, Debug, Clone, Copy)]
pub struct LobbyLayer;

/// Marker of the full-screen title screen sprite.
#[derive(Component, Debug, Clone, Copy)]
pub struct TitleLayer;

/// Z of the statistics overlay: above every battlefield layer, below the HUD.
pub const STATISTICS_Z: f32 = 9.5;
/// Z of the pause menu: above the HUD.
pub const PAUSE_Z: f32 = 11.0;
/// Z of the lobby overlay: above the HUD, below the pause menu.
pub const LOBBY_Z: f32 = 10.5;
/// Z of the title screen: the topmost full-screen layer.
pub const TITLE_Z: f32 = 12.0;

/// Visibility of the blinking overlay widgets at one instant.
///
/// Every widget has its own 500 ms clock that starts when the widget
/// appears, so widgets that appear at different times blink independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BlinkState {
    /// Visibility of each player's borrow-life hint.
    pub borrow_life: [bool; 2],
    /// Visibility of the press-any-key prompt.
    pub press_any_key: bool,
}

impl BlinkState {
    /// Every widget visible, the first half-period of each cycle.
    pub const ALL_VISIBLE: Self = Self {
        borrow_life: [true, true],
        press_any_key: true,
    };
}

/// One blinking widget of the overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum BlinkKey {
    /// Borrow-life hint of a player.
    BorrowLife(usize),
    /// Press-any-key prompt.
    PressAnyKey,
}

/// One blink clock per blinking widget.
#[derive(Debug, Default)]
pub struct BlinkClocks {
    last: Option<f64>,
    clocks: BTreeMap<BlinkKey, BlinkClock>,
}

impl BlinkClocks {
    /// Visibility of every widget of a view at a time.
    ///
    /// A widget that just appeared starts its cycle now; a widget that
    /// disappeared is forgotten so it restarts when it comes back.
    pub fn state(&mut self, view: &HudView, now: f64) -> BlinkState {
        let delta = self.last.map_or(0.0, |last| (now - last).max(0.0));
        self.last = Some(now);
        for clock in self.clocks.values_mut() {
            clock.advance(delta);
        }
        let mut wanted = Vec::new();
        if view.hud_visible {
            for (index, can) in view.can_borrow_life.iter().enumerate() {
                if *can {
                    wanted.push(BlinkKey::BorrowLife(index));
                }
            }
        }
        if view.awaiting_key {
            wanted.push(BlinkKey::PressAnyKey);
        }
        self.clocks.retain(|key, _| wanted.contains(key));
        for key in &wanted {
            self.clocks.entry(*key).or_default();
        }
        let visible = |clock: Option<&BlinkClock>| clock.is_none_or(BlinkClock::visible);
        BlinkState {
            borrow_life: [
                visible(self.clocks.get(&BlinkKey::BorrowLife(0))),
                visible(self.clocks.get(&BlinkKey::BorrowLife(1))),
            ],
            press_any_key: visible(self.clocks.get(&BlinkKey::PressAnyKey)),
        }
    }
}

/// Baked HUD state: what was last rendered and its texture.
#[derive(Resource, Default)]
pub struct HudRender {
    last: Option<(HudView, BlinkState)>,
    clocks: BlinkClocks,
    image: Option<Handle<Image>>,
    /// Texture to release once the sprite switch of the previous frame has
    /// been applied; removing it earlier makes the HUD disappear for a frame.
    pending_removal: Option<Handle<Image>>,
}

/// Snapshot of the battle HUD state.
#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HudView {
    /// Whether the HUD column and borrow hints are shown.
    pub hud_visible: bool,
    /// Remaining enemy tanks.
    pub remaining_bots: u32,
    /// Lives per player.
    pub lives: Vec<u32>,
    /// Whether each player is on autopilot.
    pub autopilot: Vec<bool>,
    /// Whether each player can borrow a life.
    pub can_borrow_life: Vec<bool>,
    /// Stage-enter curtain closure, 0..1.
    pub curtain: f64,
    /// Name shown inside the curtain.
    pub stage_name: String,
    /// GAME OVER rise progress, `None` hides the text.
    pub gameover_progress: Option<f64>,
    /// Whether the audio unlock prompt is shown.
    pub awaiting_key: bool,
}

impl Default for HudView {
    fn default() -> Self {
        Self {
            hud_visible: false,
            remaining_bots: 0,
            lives: Vec::new(),
            autopilot: Vec::new(),
            can_borrow_life: Vec::new(),
            curtain: 0.0,
            stage_name: String::new(),
            gameover_progress: None,
            awaiting_key: false,
        }
    }
}

impl HudView {
    /// Battle view snapshot of a running session.
    ///
    /// HUD visibility comes from the session, the counts from the current
    /// scene (empty before it loads), and the GAME OVER progress only exists
    /// in the game-over phase. Native audio needs no unlock gesture, so the
    /// press-any-key prompt is never requested.
    pub fn from_session(session: &GameSession) -> Self {
        let scene = session.scene.as_ref();
        Self {
            hud_visible: session.hud_visible(),
            remaining_bots: scene.map_or(0, |scene| scene.remaining_bot_count() as u32),
            lives: scene.map_or_else(Vec::new, |scene| scene.lives(&session.players)),
            autopilot: session
                .players
                .iter()
                .map(|player| player.pilot == Pilot::Autopilot)
                .collect(),
            can_borrow_life: scene
                .map_or_else(Vec::new, |scene| scene.can_borrow_life(&session.players)),
            curtain: session.curtain(),
            stage_name: session
                .stage()
                .map(|stage| stage.name.clone())
                .unwrap_or_default(),
            gameover_progress: (session.phase() == SessionPhase::Gameover)
                .then(|| session.gameover_progress()),
            awaiting_key: false,
        }
    }
}

/// Renders the whole overlay for a view with the current blink state.
pub fn render_hud(view: &HudView, blink: BlinkState) -> PixelCanvas {
    let mut canvas = PixelCanvas::new(SCREEN.0, SCREEN.1);
    if view.hud_visible {
        draw_hud_content(&mut canvas, view);
        draw_borrow_hints(&mut canvas, view, blink);
    }
    if let Some(progress) = view.gameover_progress {
        draw_gameover(&mut canvas, progress);
    }
    if view.curtain > 0.0 {
        draw_curtain(&mut canvas, view.curtain, &view.stage_name);
    }
    if view.awaiting_key && blink.press_any_key {
        draw_text(
            &mut canvas,
            "press any key",
            120 - 13 * 4,
            8 * BLOCK,
            Color::WHITE,
        );
    }
    bevy::log::debug!(
        hud = view.hud_visible,
        curtain = view.curtain,
        "hud rendered"
    );
    canvas
}

/// Draws the remaining-enemy indicator and the player lives column.
fn draw_hud_content(canvas: &mut PixelCanvas, view: &HudView) {
    let (ox, oy) = HUD_ORIGIN;
    for index in 0..view.remaining_bots {
        let x = ox + 8 * (index as i32 % 2);
        let y = oy + 8 * (index as i32 / 2);
        draw_bot_icon(canvas, x, y);
    }
    let lives_y = oy + 6 * BLOCK;
    for (index, lives) in view.lives.iter().enumerate() {
        let row = lives_y + index as i32 * BLOCK;
        draw_player_label(
            canvas,
            ox,
            row,
            index,
            view.autopilot.get(index).copied().unwrap_or(false),
        );
        draw_player_thumbnail(canvas, ox, row + BLOCK / 2);
        draw_text(
            canvas,
            &format!("{}", lives),
            ox + BLOCK / 2,
            row + BLOCK / 2,
            Color::BLACK,
        );
    }
}

/// Draws the 8x8 enemy tank icon.
fn draw_bot_icon(canvas: &mut PixelCanvas, x: i32, y: i32) {
    let black = Color::BLACK;
    canvas.rect(x + 1, y + 1, 1, 6, black);
    canvas.rect(x + 7, y + 1, 1, 6, black);
    canvas.rect(x + 2, y + 3, 5, 2, black);
    canvas.rect(x + 3, y + 2, 3, 4, black);
    canvas.rect(x + 4, y + 1, 1, 6, black);
    canvas.rect(x + 3, y + 7, 3, 1, black);
    canvas.rect(x + 4, y + 3, 1, 2, Color::srgb_u8(0x6b, 0x08, 0x00));
}

/// Draws the player label: `Ⅰp`/`Ⅱp`, or the numeral plus a red `cpu`.
fn draw_player_label(canvas: &mut PixelCanvas, x: i32, y: i32, index: usize, autopilot: bool) {
    let numeral = if index == 0 { "Ⅰ" } else { "Ⅱ" };
    if !autopilot {
        draw_text(canvas, &format!("{numeral}p"), x, y, Color::BLACK);
        return;
    }
    draw_text(canvas, numeral, x, y, Color::BLACK);
    draw_text_half(
        canvas,
        "cpu",
        x + 8,
        y + 3,
        Color::srgb_u8(0xdb, 0x2b, 0x00),
    );
}

/// Draws the 8x8 orange player tank thumbnail.
fn draw_player_thumbnail(canvas: &mut PixelCanvas, x: i32, y: i32) {
    canvas.path_with_transform(
        "M1,1 h1 v2 h1 v-1 h1 v-1 h-1 v-1 h3 v1 h-1 v1 h1 v1 h1 v-2 h1 v7 h-1 v-2 h-1 v-2 h-1 v-1 h-1 v1 h-1 v1 h1 v1 h1 v-1 h1 v2 h-1 v1 h-1 v-1 h-1 v-1 h-1 v2 h-1 v-7",
        Color::srgb_u8(0x9c, 0x4a, 0x00),
        0.0,
        x,
        y,
    );
}

/// Draws the blinking borrow-life hints centered on the spawn cells.
fn draw_borrow_hints(canvas: &mut PixelCanvas, view: &HudView, blink: BlinkState) {
    for (index, can) in view.can_borrow_life.iter().enumerate() {
        if !can || !blink.borrow_life.get(index).copied().unwrap_or(false) {
            continue;
        }
        let spawn = if index == 0 {
            PLAYER1_SPAWN
        } else {
            PLAYER2_SPAWN
        };
        let cx = FIELD_ORIGIN + spawn.x as i32 + 8;
        let cy = FIELD_ORIGIN + spawn.y as i32 + 8;
        draw_text_half(canvas, "press", cx - 10, cy - 5, Color::WHITE);
        draw_text_half(canvas, "fire", cx - 8, cy + 1, Color::WHITE);
    }
}

/// Draws the rising red GAME OVER text.
fn draw_gameover(canvas: &mut PixelCanvas, progress: f64) {
    let y = (13.0 * f64::from(BLOCK) - 6.0 * f64::from(BLOCK) * progress).round() as i32;
    draw_text(canvas, "game", 104, y, Color::srgb(1.0, 0.0, 0.0));
    draw_text(
        canvas,
        "over",
        104,
        y + BLOCK / 2,
        Color::srgb(1.0, 0.0, 0.0),
    );
}

/// Draws the closing gray curtain over the battlefield with the stage name.
fn draw_curtain(canvas: &mut PixelCanvas, progress: f64, stage_name: &str) {
    let t = progress.clamp(0.0, 1.0);
    let band = ((FIELD_SIZE as f64 / 2.0) * t).round() as u32;
    let mut sheet = PixelCanvas::new(FIELD_SIZE as u32, FIELD_SIZE as u32);
    sheet.rect(0, 0, FIELD_SIZE as u32, FIELD_SIZE as u32, GRAY);
    draw_text(
        &mut sheet,
        &format!("stage  {stage_name}"),
        5 * BLOCK,
        6 * BLOCK,
        Color::BLACK,
    );
    canvas.blit_region(
        &sheet,
        FIELD_ORIGIN,
        FIELD_ORIGIN,
        (0, 0, FIELD_SIZE as u32, band),
    );
    canvas.blit_region(
        &sheet,
        FIELD_ORIGIN,
        FIELD_ORIGIN + FIELD_SIZE - band as i32,
        (0, FIELD_SIZE as u32 - band, FIELD_SIZE as u32, band),
    );
}

/// Spawns the HUD, statistics and pause overlay sprites as children of the
/// scaled root, in bottom-to-top order.
pub(crate) fn spawn_hud(root: &mut ChildSpawnerCommands) {
    let at = |z: f32| Transform::from_xyz(SCREEN.0 as f32 / 2.0, SCREEN.1 as f32 / 2.0, z);
    root.spawn((
        StatisticsLayer,
        Sprite::default(),
        at(STATISTICS_Z),
        Visibility::Hidden,
    ));
    root.spawn((HudLayer, Sprite::default(), at(HUD_Z)));
    root.spawn((
        LobbyLayer,
        Sprite::default(),
        at(LOBBY_Z),
        Visibility::Hidden,
    ));
    root.spawn((
        PauseLayer,
        Sprite::default(),
        at(PAUSE_Z),
        Visibility::Hidden,
    ));
    root.spawn((
        TitleLayer,
        Sprite::default(),
        at(TITLE_Z),
        Visibility::Hidden,
    ));
}

/// Re-bakes the HUD canvas when the view or a blink state changes.
pub(crate) fn sync_hud(
    mut commands: Commands,
    view: Res<HudView>,
    time: Res<Time>,
    mut render: ResMut<HudRender>,
    mut images: ResMut<Assets<Image>>,
    layer: Query<Entity, With<HudLayer>>,
) {
    let Ok(entity) = layer.single() else {
        return;
    };
    if let Some(old) = render.pending_removal.take() {
        images.remove(&old);
    }
    let now = time.elapsed_secs_f64() * 1000.0;
    let blink = render.clocks.state(&view, now);
    let key = (view.clone(), blink);
    if render.last.as_ref() == Some(&key) {
        return;
    }
    let canvas = render_hud(&view, blink);
    let handle = images.add(image_from_canvas(&canvas));
    render.pending_removal = render.image.replace(handle.clone());
    commands.entity(entity).insert(Sprite::from_image(handle));
    render.last = Some(key);
}

#[cfg(test)]
#[path = "../../tests/unit/hud.rs"]
mod tests;
