//! Pause ownership of the LAN battle.
//!
//! Any side may ask for a pause, but only the owner may resume it, and a
//! second pause request changes nothing. The host decides, broadcasts the new
//! owner and freezes its logic; the guest only mirrors the decision.

use crate::protocol::Role;

/// Next pause owner after a request.
///
/// Pausing while unpaused makes the requester the owner; pausing while paused
/// keeps the current owner; resuming clears it only for the owner.
pub fn next_paused_by(current: Option<Role>, who: Role, paused: bool) -> Option<Role> {
    if paused {
        current.or(Some(who))
    } else if current == Some(who) {
        None
    } else {
        current
    }
}

/// One pause request of the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseRequest {
    /// Escape toggle: pause when unpaused, resume otherwise.
    Toggle,
    /// Window hidden: always pause.
    Background,
    /// Guest request with its wanted state.
    Guest(bool),
    /// Pause-menu resume action.
    MenuResume,
}

impl PauseRequest {
    /// Requester and wanted state of this request.
    pub fn resolve(self, owner: Option<Role>) -> (Role, bool) {
        match self {
            Self::Toggle => (Role::Host, owner.is_none()),
            Self::Background => (Role::Host, true),
            Self::Guest(wanted) => (Role::Guest, wanted),
            Self::MenuResume => (Role::Host, false),
        }
    }
}

/// Host-side pause state and its authoritative decisions.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HostPause {
    owner: Option<Role>,
    ended: bool,
}

impl HostPause {
    /// Current owner, `None` when running.
    pub fn owner(&self) -> Option<Role> {
        self.owner
    }

    /// Whether the battle is paused.
    pub fn paused(&self) -> bool {
        self.owner.is_some()
    }

    /// Marks the battle as ended: later requests are ignored.
    pub fn set_ended(&mut self, ended: bool) {
        self.ended = ended;
    }

    /// Applies one request.
    ///
    /// Returns the new owner when it changed, to be broadcast as the `paused`
    /// message (`Some(None)` means resumed). Unchanged results and ended games
    /// return `None`. On a resume the caller resets its clock and releases
    /// held keys; on any change it plays the pause sound.
    pub fn request(&mut self, request: PauseRequest) -> Option<Option<Role>> {
        if self.ended {
            return None;
        }
        let (who, wanted) = request.resolve(self.owner);
        let next = next_paused_by(self.owner, who, wanted);
        if next == self.owner {
            return None;
        }
        self.owner = next;
        tracing::debug!(owner = ?next, ?request, "pause owner changed");
        Some(next)
    }
}

/// Guest-side mirror of the host's pause decisions.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GuestPause {
    owner: Option<Role>,
}

impl GuestPause {
    /// Last owner sent by the host.
    pub fn owner(&self) -> Option<Role> {
        self.owner
    }

    /// Whether the battle is paused.
    pub fn paused(&self) -> bool {
        self.owner.is_some()
    }

    /// Wanted state sent when Escape is pressed: the opposite of the mirror.
    pub fn request_toggle(&self) -> bool {
        self.owner.is_none()
    }

    /// Wanted state sent when the window hides: always pause.
    pub fn request_background(&self) -> bool {
        true
    }

    /// Applies the host's `paused` notification.
    ///
    /// Returns whether the caller must release every held key; it does that on
    /// any notification, so keys used in the pause menu never act after resume.
    pub fn notified(&mut self, by: Option<Role>) -> bool {
        self.owner = by;
        tracing::debug!(owner = ?by, "pause notification applied");
        true
    }

    /// Whether input samples may be sent: not while paused.
    pub fn sends_input(&self) -> bool {
        self.owner.is_none()
    }
}

#[cfg(test)]
#[path = "../tests/unit/pause.rs"]
mod tests;
