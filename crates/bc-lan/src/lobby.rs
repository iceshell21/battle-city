//! LAN lobby entry model: pages, render priority, focus and actions.
//!
//! The lobby is a model of keys and actions; the pixel layout is adapter
//! specific. The caller owns routing (page changes), the connection and the
//! messages sent to the relay.

use crate::client::{LanState, LanStatus};
use crate::protocol::{LanResult, Role, RoomInfo};

/// A key of the lobby.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LobbyKey {
    /// Move up.
    Up,
    /// Move down.
    Down,
    /// Move left.
    Left,
    /// Move right.
    Right,
    /// Activate.
    Confirm,
    /// Go back.
    Back,
}

/// Page of the lobby route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LobbyPage {
    /// Room list.
    #[default]
    List,
    /// Create a room.
    Create,
    /// Inside a room.
    Room,
}

impl LobbyPage {
    /// Name used by the route.
    pub fn route_name(self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Create => "create",
            Self::Room => "room",
        }
    }
}

/// Screen chosen by the render priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LobbyScreen {
    /// Host battle overlays the lobby.
    HostBattle,
    /// Guest battle overlays the lobby.
    GuestBattle,
    /// Not connected: retry or back.
    Connection,
    /// Create page.
    Create,
    /// Room page.
    Room,
    /// Room list.
    List,
}

/// Action requested by a key or a state change.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LobbyAction {
    /// Nothing to do.
    #[default]
    None,
    /// Open a connection (retry).
    Connect,
    /// Replace the lobby route.
    Navigate(LobbyPage),
    /// Leave the lobby for the title.
    Back,
    /// Join a room.
    Join(u32),
    /// Leave the current room.
    Leave,
    /// Create a room with the trimmed name and the starting stage.
    Create {
        /// Trimmed room name.
        name: String,
        /// Starting stage name.
        stage: String,
    },
    /// Send the picked stage to the relay.
    SetStage(String),
    /// Start the battle (host, two players).
    Start,
}

/// Focus of the connection page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnectionFocus {
    /// Retry the connection.
    #[default]
    Retry,
    /// Return to the title.
    Back,
}

/// Focus of the room list: a room or one of the two buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListFocus {
    /// A room by id.
    Room(u32),
    /// The create button.
    #[default]
    Create,
    /// The back button.
    Back,
}

/// Focus of the create page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CreateFocus {
    /// The room name.
    Name,
    /// The starting stage.
    Stage,
    /// The create button.
    #[default]
    Create,
    /// The cancel button.
    Cancel,
}

/// Key delivered to the room-name input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameKey {
    /// A typed character.
    Char(char),
    /// Remove the last character.
    Backspace,
    /// Finish editing.
    Enter,
    /// Cancel editing.
    Escape,
}

/// Editable fields of the create page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CreateForm {
    /// Room name, at most 12 characters.
    pub name: String,
    /// Selected stage index, clamped against the catalog.
    pub stage_index: usize,
    /// Focused row.
    pub focus: CreateFocus,
    /// Whether the name input owns the keys.
    pub editing: bool,
}

impl CreateForm {
    /// Maximum room-name length.
    pub const MAX_NAME: usize = 12;

    /// Stage index clamped to the catalog.
    pub fn clamped_stage(&self, stages: &[String]) -> usize {
        if stages.is_empty() {
            0
        } else {
            self.stage_index.min(stages.len() - 1)
        }
    }

    /// Name of the selected stage, `1` when the catalog is empty.
    pub fn stage_name<'a>(&self, stages: &'a [String]) -> &'a str {
        stages
            .get(self.clamped_stage(stages))
            .map(String::as_str)
            .unwrap_or("1")
    }

    /// Appends a character while below the length limit.
    pub fn push_char(&mut self, character: char) {
        if self.name.chars().count() < Self::MAX_NAME {
            self.name.push(character);
        }
    }

    /// Removes the last character.
    pub fn backspace(&mut self) {
        self.name.pop();
    }

    /// Handles a key of the name input.
    pub fn name_key(&mut self, key: NameKey) {
        match key {
            NameKey::Char(character) => self.push_char(character),
            NameKey::Backspace => self.backspace(),
            NameKey::Enter | NameKey::Escape => self.editing = false,
        }
    }

    /// Handles a menu key of the create page.
    ///
    /// Menu keys are ignored while the name is being edited.
    pub fn handle_key(&mut self, key: LobbyKey, stages: &[String]) -> LobbyAction {
        if self.editing {
            return LobbyAction::None;
        }
        match key {
            LobbyKey::Up => {
                self.focus = self.previous_row();
                LobbyAction::None
            }
            LobbyKey::Down => {
                self.focus = self.next_row();
                LobbyAction::None
            }
            LobbyKey::Left | LobbyKey::Right => self.adjust(key, stages),
            LobbyKey::Confirm => match self.focus {
                CreateFocus::Name => {
                    self.editing = true;
                    LobbyAction::None
                }
                CreateFocus::Stage => {
                    self.focus = CreateFocus::Create;
                    LobbyAction::None
                }
                CreateFocus::Create => LobbyAction::Create {
                    name: self.name.trim().to_string(),
                    stage: self.stage_name(stages).to_string(),
                },
                CreateFocus::Cancel => LobbyAction::Navigate(LobbyPage::List),
            },
            LobbyKey::Back => LobbyAction::Navigate(LobbyPage::List),
        }
    }

    /// First item of the previous row, wrapping.
    fn previous_row(&self) -> CreateFocus {
        match self.focus {
            CreateFocus::Name => CreateFocus::Create,
            CreateFocus::Stage => CreateFocus::Name,
            CreateFocus::Create | CreateFocus::Cancel => CreateFocus::Stage,
        }
    }

    /// First item of the next row, wrapping.
    fn next_row(&self) -> CreateFocus {
        match self.focus {
            CreateFocus::Name => CreateFocus::Stage,
            CreateFocus::Stage => CreateFocus::Create,
            CreateFocus::Create | CreateFocus::Cancel => CreateFocus::Name,
        }
    }

    /// Left/right: stage selection or create/cancel toggle.
    fn adjust(&mut self, key: LobbyKey, stages: &[String]) -> LobbyAction {
        match self.focus {
            CreateFocus::Stage => {
                let step = if key == LobbyKey::Left { -1 } else { 1 };
                let max = stages.len().saturating_sub(1) as i32;
                self.stage_index = (self.stage_index as i32 + step).clamp(0, max) as usize;
                LobbyAction::None
            }
            CreateFocus::Create => {
                self.focus = CreateFocus::Cancel;
                LobbyAction::None
            }
            CreateFocus::Cancel => {
                self.focus = CreateFocus::Create;
                LobbyAction::None
            }
            CreateFocus::Name => LobbyAction::None,
        }
    }
}

/// Focus of the host room page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RoomFocus {
    /// The stage picker.
    Stage,
    /// The start button.
    #[default]
    Start,
    /// The leave button.
    Leave,
}

/// One seat row of the room page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    /// Player numeral.
    pub label: &'static str,
    /// Whether the seat is occupied.
    pub ready: bool,
    /// Whether it is the local player's seat.
    pub own: bool,
}

/// Seats of the current room: host then guest.
pub fn seats(state: &LanState) -> Vec<Seat> {
    let players = state.room.as_ref().map_or(1, |room| room.players);
    vec![
        Seat {
            label: "Ⅰp",
            ready: true,
            own: state.role == Some(Role::Host),
        },
        Seat {
            label: "Ⅱp",
            ready: players >= 2,
            own: state.role == Some(Role::Guest),
        },
    ]
}

/// Status line of the room page.
pub fn room_status(state: &LanState) -> &'static str {
    if state.role == Some(Role::Guest) {
        return "waiting for Ⅰp to start";
    }
    if state.room.as_ref().is_some_and(|room| room.players >= 2) {
        "press fire to start"
    } else {
        "waiting for Ⅱp to join"
    }
}

/// Lobby navigation state.
#[derive(Debug)]
pub struct Lobby {
    /// Current page.
    pub page: LobbyPage,
    /// Focus of the connection page.
    pub connection_focus: ConnectionFocus,
    /// Focus of the room list.
    pub list_focus: ListFocus,
    /// Editable fields of the create page.
    pub create: CreateForm,
    /// Focus of the host room page.
    pub room_focus: RoomFocus,
}

impl Default for Lobby {
    fn default() -> Self {
        Self::new()
    }
}

impl Lobby {
    /// Creates the lobby on the room list with the button focused.
    pub fn new() -> Self {
        Self {
            page: LobbyPage::List,
            connection_focus: ConnectionFocus::Retry,
            list_focus: ListFocus::Create,
            create: CreateForm::default(),
            room_focus: RoomFocus::default(),
        }
    }

    /// Handles one key of the create page.
    pub fn handle_create_key(&mut self, key: LobbyKey, stages: &[String]) -> LobbyAction {
        self.create.handle_key(key, stages)
    }

    /// Handles one key of the room page.
    ///
    /// The guest can only leave; the host picks a stage, starts with two
    /// players or leaves.
    pub fn handle_room_key(
        &mut self,
        key: LobbyKey,
        state: &LanState,
        stages: &[String],
    ) -> LobbyAction {
        if state.room.is_none() {
            return LobbyAction::Navigate(LobbyPage::List);
        }
        if state.role == Some(Role::Guest) {
            return match key {
                LobbyKey::Confirm | LobbyKey::Back => LobbyAction::Leave,
                _ => LobbyAction::None,
            };
        }
        match key {
            LobbyKey::Up => {
                self.room_focus = match self.room_focus {
                    RoomFocus::Stage => RoomFocus::Leave,
                    RoomFocus::Start => RoomFocus::Stage,
                    RoomFocus::Leave => RoomFocus::Start,
                };
                LobbyAction::None
            }
            LobbyKey::Down => {
                self.room_focus = match self.room_focus {
                    RoomFocus::Stage => RoomFocus::Start,
                    RoomFocus::Start => RoomFocus::Leave,
                    RoomFocus::Leave => RoomFocus::Stage,
                };
                LobbyAction::None
            }
            LobbyKey::Left | LobbyKey::Right => match self.room_focus {
                RoomFocus::Stage => {
                    let stage = state
                        .room
                        .as_ref()
                        .map(|room| room.stage.as_str())
                        .unwrap_or("1");
                    let current = stages
                        .iter()
                        .position(|candidate| candidate == stage)
                        .unwrap_or(0);
                    let step = if key == LobbyKey::Left { -1 } else { 1 };
                    let next = (current as i32 + step)
                        .clamp(0, stages.len().saturating_sub(1) as i32)
                        as usize;
                    stages.get(next).map_or(LobbyAction::None, |name| {
                        LobbyAction::SetStage(name.clone())
                    })
                }
                RoomFocus::Start => {
                    self.room_focus = RoomFocus::Leave;
                    LobbyAction::None
                }
                RoomFocus::Leave => {
                    self.room_focus = RoomFocus::Start;
                    LobbyAction::None
                }
            },
            LobbyKey::Confirm => match self.room_focus {
                RoomFocus::Stage => LobbyAction::None,
                RoomFocus::Start => {
                    if state.room.as_ref().is_some_and(|room| room.players >= 2) {
                        LobbyAction::Start
                    } else {
                        LobbyAction::None
                    }
                }
                RoomFocus::Leave => LobbyAction::Leave,
            },
            LobbyKey::Back => LobbyAction::Leave,
        }
    }

    /// Screen shown now, by priority: battle, connection, create, room, list.
    pub fn screen(&self, state: &LanState) -> Option<LobbyScreen> {
        if state.playing && state.role == Some(Role::Host) && state.room.is_some() {
            return Some(LobbyScreen::HostBattle);
        }
        if state.playing && state.role == Some(Role::Guest) {
            return Some(LobbyScreen::GuestBattle);
        }
        if state.status != LanStatus::Open {
            return Some(LobbyScreen::Connection);
        }
        match self.page {
            LobbyPage::Create => Some(LobbyScreen::Create),
            LobbyPage::Room => state.room.as_ref().map(|_| LobbyScreen::Room),
            LobbyPage::List => Some(LobbyScreen::List),
        }
    }

    /// Applies a route change made by the user or the application.
    ///
    /// Leaving the room page while in a room asks to leave it.
    pub fn page_changed(&mut self, page: LobbyPage, state: &LanState) -> LobbyAction {
        self.page = page;
        if page != LobbyPage::Room && state.room.is_some() {
            tracing::debug!(?page, "lobby page left the room");
            return LobbyAction::Leave;
        }
        LobbyAction::None
    }

    /// Applies a room membership change made by the relay.
    ///
    /// A room forces the room page; losing it while on that page returns to
    /// the list.
    pub fn membership_changed(&mut self, state: &LanState) -> LobbyAction {
        if state.room.is_some() && self.page != LobbyPage::Room {
            self.page = LobbyPage::Room;
            return LobbyAction::Navigate(LobbyPage::Room);
        }
        if state.room.is_none() && self.page == LobbyPage::Room {
            self.page = LobbyPage::List;
            return LobbyAction::Navigate(LobbyPage::List);
        }
        LobbyAction::None
    }

    /// Handles one key of the connection or room-list screen.
    ///
    /// The create and room pages use [`Lobby::handle_create_key`] and
    /// [`Lobby::handle_room_key`], which need the stage catalog.
    pub fn handle_key(
        &mut self,
        key: LobbyKey,
        state: &LanState,
        rooms: &[RoomInfo],
    ) -> LobbyAction {
        if state.status != LanStatus::Open {
            return self.connection_key(key);
        }
        match self.page {
            LobbyPage::List => self.list_key(key, rooms),
            LobbyPage::Create | LobbyPage::Room => LobbyAction::None,
        }
    }

    /// Keys of the connection page.
    fn connection_key(&mut self, key: LobbyKey) -> LobbyAction {
        match key {
            LobbyKey::Left | LobbyKey::Right => {
                self.connection_focus = match self.connection_focus {
                    ConnectionFocus::Retry => ConnectionFocus::Back,
                    ConnectionFocus::Back => ConnectionFocus::Retry,
                };
                LobbyAction::None
            }
            LobbyKey::Confirm => match self.connection_focus {
                ConnectionFocus::Retry => LobbyAction::Connect,
                ConnectionFocus::Back => LobbyAction::Back,
            },
            LobbyKey::Back => LobbyAction::Back,
            _ => LobbyAction::None,
        }
    }

    /// Keys of the room list.
    fn list_key(&mut self, key: LobbyKey, rooms: &[RoomInfo]) -> LobbyAction {
        if let ListFocus::Room(id) = self.list_focus {
            if !rooms.iter().any(|room| room.id == id) {
                self.list_focus = ListFocus::Create;
            }
        }
        let mut order: Vec<ListFocus> = rooms.iter().map(|room| ListFocus::Room(room.id)).collect();
        order.push(ListFocus::Create);
        order.push(ListFocus::Back);
        let index = order
            .iter()
            .position(|focus| *focus == self.list_focus)
            .unwrap_or(0);
        match key {
            LobbyKey::Up => {
                self.list_focus = order[index.saturating_sub(1)];
                LobbyAction::None
            }
            LobbyKey::Down => {
                self.list_focus = order[(index + 1).min(order.len() - 1)];
                LobbyAction::None
            }
            LobbyKey::Left | LobbyKey::Right
                if matches!(self.list_focus, ListFocus::Create | ListFocus::Back) =>
            {
                self.list_focus = if self.list_focus == ListFocus::Create {
                    ListFocus::Back
                } else {
                    ListFocus::Create
                };
                LobbyAction::None
            }
            LobbyKey::Confirm => match self.list_focus {
                ListFocus::Room(id) => rooms
                    .iter()
                    .find(|room| room.id == id && room.joinable())
                    .map_or(LobbyAction::None, |room| {
                        tracing::debug!(room = room.id, "lobby join requested");
                        LobbyAction::Join(room.id)
                    }),
                ListFocus::Create => LobbyAction::Navigate(LobbyPage::Create),
                ListFocus::Back => LobbyAction::Back,
            },
            LobbyKey::Back => LobbyAction::Back,
            _ => LobbyAction::None,
        }
    }
}

/// Six-character right-aligned score trimmed for the result line; zero shows
/// two digits.
fn score_text(score: u32) -> String {
    let text = if score == 0 {
        String::from("00")
    } else {
        score.to_string()
    };
    format!("{text:>6}").trim().to_string()
}

/// Formats the last-result line of the room page.
pub fn result_line(result: &LanResult) -> String {
    let outcome = if result.cleared {
        String::from("all cleared")
    } else {
        format!("game over at stage {}", result.stage_name)
    };
    let scores = result
        .scores
        .iter()
        .enumerate()
        .map(|(index, score)| {
            format!(
                "{}-{}",
                if index == 0 { "Ⅰp" } else { "Ⅱp" },
                score_text(*score)
            )
        })
        .collect::<Vec<_>>()
        .join("  ");
    format!("last: {outcome}  {scores}")
}

#[cfg(test)]
#[path = "../tests/unit/lobby.rs"]
mod tests;
