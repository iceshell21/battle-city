//! LAN lobby adapter: rendering and keyboard mapping.
//!
//! The pure `bc_lan::lobby::Lobby` model decides focus, pages and actions; this
//! module paints the current screen on a 256x240 canvas and maps native
//! keyboard events onto the model.

use bc_core::map::ParsedStage;
use bc_lan::{
    result_line, room_status, seats, ConnectionFocus, CreateFocus, LanState, LanStatus, ListFocus,
    Lobby, LobbyKey, LobbyPage, LobbyScreen, NameKey, Role, RoomFocus, RoomStatus,
};
use bevy::input::keyboard::{Key, KeyCode as PhysicalKey, KeyboardInput};
use bevy::prelude::*;

use crate::render::atlas::SpriteAtlas;
use crate::render::draw::PixelCanvas;
use crate::render::preview::render_stage_preview;
use crate::render::text::{draw_text, draw_text_half, supports_char, text_width};
use crate::render::ui::SCREEN_BACKGROUND;
use crate::screens::pause::MenuKey;
use crate::screens::route::LobbyView;

/// Width of the logical screen.
const SCREEN_WIDTH: i32 = 256;
/// Height of the logical screen.
const SCREEN_HEIGHT: i32 = 240;
/// Gray of hints and inactive text.
const GRAY: Color = Color::srgb_u8(0x99, 0x99, 0x99);
/// Red of notices.
const RED: Color = Color::srgb_u8(0xdb, 0x2b, 0x00);
/// Number of visible room rows.
const VISIBLE_ROOMS: usize = 6;
/// Width of the stage preview box in the create page.
const PREVIEW_SIZE: i32 = 80;
/// Source size of the stage preview image.
const PREVIEW_SOURCE: f64 = 208.0;

/// Route page of a lobby view.
pub fn lobby_view_page(view: LobbyView) -> LobbyPage {
    match view {
        LobbyView::List => LobbyPage::List,
        LobbyView::Create => LobbyPage::Create,
        LobbyView::Room => LobbyPage::Room,
    }
}

/// Route view of a lobby page.
pub fn page_view(page: LobbyPage) -> LobbyView {
    match page {
        LobbyPage::List => LobbyView::List,
        LobbyPage::Create => LobbyView::Create,
        LobbyPage::Room => LobbyView::Room,
    }
}

/// Lobby key of a shared menu key.
pub fn lobby_key_from_menu(key: MenuKey) -> LobbyKey {
    match key {
        MenuKey::Up => LobbyKey::Up,
        MenuKey::Down => LobbyKey::Down,
        MenuKey::Left => LobbyKey::Left,
        MenuKey::Right => LobbyKey::Right,
        MenuKey::Confirm => LobbyKey::Confirm,
        MenuKey::Back => LobbyKey::Back,
    }
}

/// Text input key of a keyboard event while the room name is edited.
pub fn name_key_from_key(event: &KeyboardInput) -> Option<NameKey> {
    match event.key_code {
        PhysicalKey::Backspace => return Some(NameKey::Backspace),
        PhysicalKey::Enter => return Some(NameKey::Enter),
        PhysicalKey::Escape => return Some(NameKey::Escape),
        _ => {}
    }
    match &event.logical_key {
        Key::Character(text) => text
            .chars()
            .next()
            .filter(|character| supports_char(*character))
            .map(NameKey::Char),
        _ => None,
    }
}

/// Draws a white outline around a black panel.
fn draw_outline(canvas: &mut PixelCanvas, x: i32, y: i32, width: i32, height: i32, color: Color) {
    canvas.rect(x, y, width as u32, 1, color);
    canvas.rect(x, y + height - 1, width as u32, 1, color);
    canvas.rect(x, y, 1, height as u32, color);
    canvas.rect(x + width - 1, y, 1, height as u32, color);
}

/// Draws a centered text line.
fn draw_centered(canvas: &mut PixelCanvas, content: &str, y: i32, color: Color) {
    let x = (SCREEN_WIDTH - text_width(content)) / 2;
    draw_text(canvas, content, x, y, color);
}

/// Draws a line that fits the screen, using half-scale glyphs when long.
fn draw_fitted(canvas: &mut PixelCanvas, content: &str, y: i32, color: Color) {
    let count = content.chars().count() as i32;
    if count <= 30 {
        draw_centered(canvas, content, y, color);
    } else {
        let x = (SCREEN_WIDTH - count * 4) / 2;
        draw_text_half(canvas, content, x, y, color);
    }
}

/// Draws one button with a focus outline and returns its width.
fn draw_button(
    canvas: &mut PixelCanvas,
    label: &str,
    x: i32,
    y: i32,
    focused: bool,
    enabled: bool,
) -> i32 {
    let width = text_width(label) + 12;
    canvas.rect(x, y, width as u32, 16, Color::BLACK);
    if focused {
        draw_outline(canvas, x, y, width, 16, Color::WHITE);
    }
    let color = if enabled { Color::WHITE } else { GRAY };
    draw_text(canvas, label, x + 6, y + 4, color);
    width
}

/// Draws a centered pair of buttons.
fn draw_button_pair(
    canvas: &mut PixelCanvas,
    left: (&str, bool, bool),
    right: (&str, bool, bool),
    y: i32,
) {
    let left_width = text_width(left.0) + 12;
    let right_width = text_width(right.0) + 12;
    let gap = 16;
    let total = left_width + gap + right_width;
    let x = (SCREEN_WIDTH - total) / 2;
    draw_button(canvas, left.0, x, y, left.1, left.2);
    draw_button(canvas, right.0, x + left_width + gap, y, right.1, right.2);
}

/// Draws the connection page.
fn draw_connection(canvas: &mut PixelCanvas, lobby: &Lobby, state: &LanState) {
    draw_centered(canvas, "lan battle", 24, Color::WHITE);
    let status = match state.status {
        LanStatus::Connecting => "connecting...",
        LanStatus::Open => "connected",
        LanStatus::Closed => "not connected",
    };
    draw_centered(canvas, status, 72, Color::WHITE);
    if let Some(notice) = &state.notice {
        draw_fitted(canvas, notice, 96, GRAY);
    }
    draw_button_pair(
        canvas,
        (
            "retry",
            lobby.connection_focus == ConnectionFocus::Retry,
            true,
        ),
        (
            "back",
            lobby.connection_focus == ConnectionFocus::Back,
            true,
        ),
        160,
    );
    draw_centered(canvas, "arrows move  enter select  esc back", 216, GRAY);
}

/// Draws one room row of the room list.
fn draw_room_row(canvas: &mut PixelCanvas, room: &bc_lan::RoomInfo, y: i32, focused: bool) {
    if focused {
        canvas.rect(12, y - 3, 232, 14, Color::BLACK);
        draw_outline(canvas, 12, y - 3, 232, 14, Color::WHITE);
    }
    let color = if room.joinable() { Color::WHITE } else { GRAY };
    let name: String = room.name.chars().take(10).collect();
    draw_text(canvas, &name, 18, y, color);
    draw_text(canvas, &format!("s:{}", room.stage), 106, y, color);
    draw_text(canvas, &format!("{}/2", room.players), 152, y, color);
    let status = match room.status() {
        RoomStatus::Playing => "playing",
        RoomStatus::Waiting => "waiting",
        RoomStatus::Full => "full",
    };
    draw_text(canvas, status, 184, y, color);
}

/// Draws the room list page.
fn draw_list(canvas: &mut PixelCanvas, lobby: &Lobby, state: &LanState) {
    draw_centered(canvas, "lan battle", 16, Color::WHITE);
    if let Some(url) = state.lan_urls.first() {
        draw_text_half(canvas, &format!("share {url}"), 16, 34, GRAY);
    }
    if state.rooms.is_empty() {
        draw_centered(canvas, "no rooms yet", 80, GRAY);
    } else {
        let focus_index = state
            .rooms
            .iter()
            .position(|room| ListFocus::Room(room.id) == lobby.list_focus)
            .unwrap_or(0);
        let start = if state.rooms.len() <= VISIBLE_ROOMS {
            0
        } else {
            focus_index
                .saturating_sub(VISIBLE_ROOMS - 1)
                .min(state.rooms.len() - VISIBLE_ROOMS)
        };
        let end = (start + VISIBLE_ROOMS).min(state.rooms.len());
        for (offset, room) in state.rooms[start..end].iter().enumerate() {
            let focused = lobby.list_focus == ListFocus::Room(room.id);
            draw_room_row(canvas, room, 56 + offset as i32 * 18, focused);
        }
        if state.rooms.len() > VISIBLE_ROOMS {
            let counter = format!("{}-{} / {}", start + 1, end, state.rooms.len());
            draw_text(canvas, &counter, 200, 34, GRAY);
        }
    }
    if let Some(notice) = &state.notice {
        draw_fitted(canvas, notice, 164, RED);
    }
    draw_button_pair(
        canvas,
        ("create room", lobby.list_focus == ListFocus::Create, true),
        ("back", lobby.list_focus == ListFocus::Back, true),
        184,
    );
    draw_centered(canvas, "arrows move  enter select  esc back", 220, GRAY);
}

/// Draws the create room page.
fn draw_create(
    canvas: &mut PixelCanvas,
    lobby: &Lobby,
    state: &LanState,
    stages: &[ParsedStage],
    atlas: &SpriteAtlas,
) {
    draw_centered(canvas, "create room", 16, Color::WHITE);
    let form = &lobby.create;
    let names: Vec<String> = stages.iter().map(|stage| stage.name.clone()).collect();
    draw_text(canvas, "name", 16, 46, Color::WHITE);
    canvas.rect(64, 42, 160, 16, Color::BLACK);
    if form.focus == CreateFocus::Name {
        draw_outline(canvas, 64, 42, 160, 16, Color::WHITE);
    }
    if form.editing {
        let shown = format!("{}_", form.name);
        draw_text(canvas, &shown, 70, 46, Color::WHITE);
    } else if form.name.is_empty() {
        draw_text(canvas, "room name", 70, 46, GRAY);
    } else {
        draw_text(canvas, &form.name, 70, 46, Color::WHITE);
    }
    draw_text(canvas, "stage", 16, 72, Color::WHITE);
    canvas.rect(64, 68, 160, 16, Color::BLACK);
    if form.focus == CreateFocus::Stage {
        draw_outline(canvas, 64, 68, 160, 16, Color::WHITE);
    }
    let stage_label = if names.is_empty() {
        String::from("< 1 >")
    } else {
        format!(
            "< {}: {} >",
            form.clamped_stage(&names) + 1,
            form.stage_name(&names)
        )
    };
    draw_text(canvas, &stage_label, 70, 72, Color::WHITE);
    canvas.rect(
        86,
        92,
        PREVIEW_SIZE as u32 + 4,
        PREVIEW_SIZE as u32 + 4,
        Color::BLACK,
    );
    let preview_x = 88;
    let preview_y = 94;
    let index = form.clamped_stage(&names);
    match stages.get(index) {
        Some(stage) => match render_stage_preview(&stage.terrain, atlas) {
            Ok(preview) => canvas.blit_resampled(
                &preview,
                preview_x,
                preview_y,
                f64::from(PREVIEW_SIZE) / PREVIEW_SOURCE,
            ),
            Err(error) => {
                bevy::log::debug!(%error, "lobby stage preview failed");
                canvas.rect(
                    preview_x,
                    preview_y,
                    PREVIEW_SIZE as u32,
                    PREVIEW_SIZE as u32,
                    Color::BLACK,
                );
            }
        },
        None => {
            canvas.rect(
                preview_x,
                preview_y,
                PREVIEW_SIZE as u32,
                PREVIEW_SIZE as u32,
                Color::BLACK,
            );
        }
    }
    draw_button_pair(
        canvas,
        (
            "create",
            form.focus == CreateFocus::Create,
            !form.name.trim().is_empty(),
        ),
        ("cancel", form.focus == CreateFocus::Cancel, true),
        186,
    );
    if let Some(notice) = &state.notice {
        draw_fitted(canvas, notice, 208, RED);
    }
    draw_centered(canvas, "enter edit  arrows select  esc back", 226, GRAY);
}

/// Draws the room page.
fn draw_room(canvas: &mut PixelCanvas, lobby: &Lobby, state: &LanState, blink_on: bool) {
    let room_name = state
        .room
        .as_ref()
        .map(|room| room.name.as_str())
        .unwrap_or("room");
    draw_centered(canvas, &format!("room {room_name}"), 16, Color::WHITE);
    for (index, seat) in seats(state).iter().enumerate() {
        let y = 40 + index as i32 * 14;
        let status = if seat.ready { "ready" } else { "empty" };
        let own = if seat.own { " (you)" } else { "" };
        let line = format!("{}  {status}{own}", seat.label);
        let color = if seat.own { Color::WHITE } else { GRAY };
        draw_text(canvas, &line, 32, y, color);
    }
    let stage = state
        .room
        .as_ref()
        .map(|room| room.stage.as_str())
        .unwrap_or("1");
    let is_host = state.role == Some(Role::Host);
    draw_text(canvas, "stage", 32, 78, Color::WHITE);
    canvas.rect(80, 74, 144, 16, Color::BLACK);
    if is_host && lobby.room_focus == RoomFocus::Stage {
        draw_outline(canvas, 80, 74, 144, 16, Color::WHITE);
    }
    let stage_label = if is_host {
        format!("< {} >", stage)
    } else {
        stage.to_string()
    };
    draw_text(canvas, &stage_label, 86, 78, Color::WHITE);
    if blink_on {
        let status = room_status(state);
        let color = if is_host && state.room.as_ref().is_some_and(|room| room.players >= 2) {
            Color::WHITE
        } else {
            GRAY
        };
        draw_centered(canvas, status, 104, color);
    }
    if let Some(result) = &state.last_result {
        draw_fitted(canvas, &result_line(result), 124, GRAY);
    }
    if let Some(notice) = &state.notice {
        draw_fitted(canvas, notice, 144, RED);
    }
    if is_host {
        let can_start = state
            .room
            .as_ref()
            .is_some_and(|room| room.players >= 2 && !room.playing);
        draw_button_pair(
            canvas,
            ("start", lobby.room_focus == RoomFocus::Start, can_start),
            ("leave", lobby.room_focus == RoomFocus::Leave, true),
            170,
        );
    } else {
        let width = text_width("leave") + 12;
        draw_button(canvas, "leave", (SCREEN_WIDTH - width) / 2, 170, true, true);
    }
    draw_centered(canvas, "arrows move  enter select  esc back", 220, GRAY);
}

/// Renders the lobby screen to a 256x240 canvas.
pub fn render_lobby_canvas(
    screen: LobbyScreen,
    lobby: &Lobby,
    state: &LanState,
    stages: &[ParsedStage],
    atlas: &SpriteAtlas,
    blink_on: bool,
) -> PixelCanvas {
    let mut canvas = PixelCanvas::new(SCREEN_WIDTH as u32, SCREEN_HEIGHT as u32);
    canvas.rect(
        0,
        0,
        SCREEN_WIDTH as u32,
        SCREEN_HEIGHT as u32,
        SCREEN_BACKGROUND,
    );
    match screen {
        LobbyScreen::Connection => draw_connection(&mut canvas, lobby, state),
        LobbyScreen::List => draw_list(&mut canvas, lobby, state),
        LobbyScreen::Create => draw_create(&mut canvas, lobby, state, stages, atlas),
        LobbyScreen::Room => draw_room(&mut canvas, lobby, state, blink_on),
        LobbyScreen::HostBattle | LobbyScreen::GuestBattle => {}
    }
    bevy::log::debug!(?screen, "lobby canvas rendered");
    canvas
}

#[cfg(test)]
#[path = "../../tests/unit/lan_lobby.rs"]
mod tests;
