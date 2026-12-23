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

/// Lobby navigation state.
#[derive(Debug)]
pub struct Lobby {
    /// Current page.
    pub page: LobbyPage,
    /// Focus of the connection page.
    pub connection_focus: ConnectionFocus,
    /// Focus of the room list.
    pub list_focus: ListFocus,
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

    /// Handles one key of the current screen.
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
