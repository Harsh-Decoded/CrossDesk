//! Session lifecycle as an explicit state machine.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::PermissionSet;

/// Why a session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CloseReason {
    ViewerDisconnected,
    HostDisconnected,
    AuthenticationFailed,
    ConsentDenied,
    ConsentTimedOut,
    DeviceRevoked,
    ProtocolViolation,
    VersionMismatch,
    NetworkLost,
    TooManyAttempts,
    /// The host could not capture its screen.
    ScreenUnavailable,
    /// Too many people are connected, or someone else is being asked about.
    Busy,
}

impl CloseReason {
    /// Why a session ended, written for the person using the app.
    pub const fn describe(self) -> &'static str {
        match self {
            Self::ViewerDisconnected => "The viewer ended the session.",
            Self::HostDisconnected => "The other device ended the session.",
            Self::AuthenticationFailed => "Wrong password or the device is not trusted.",
            Self::ConsentDenied => "The person at the other device declined.",
            Self::ConsentTimedOut => "Nobody answered the request in time.",
            Self::DeviceRevoked => "This device's access was removed.",
            Self::ProtocolViolation => "The other side sent unexpected data.",
            Self::VersionMismatch => "The two apps are on incompatible versions. Update both.",
            Self::NetworkLost => "The network connection was lost.",
            Self::TooManyAttempts => "Too many failed attempts. Wait and try again.",
            Self::ScreenUnavailable => "The other device could not share its screen.",
            Self::Busy => "The other device is busy. Try again in a moment.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionState {
    Connecting,
    Handshaking,
    Authenticating,
    Active { permissions: PermissionSet },
    Closed { reason: CloseReason },
}

/// Something that happened to a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEvent {
    Connected,
    HelloExchanged,
    Authorized { permissions: PermissionSet },
    PermissionsChanged { permissions: PermissionSet },
    Closed { reason: CloseReason },
}

#[derive(Debug, Error, PartialEq, Eq)]
#[error("event {event:?} is not allowed in state {state:?}")]
pub struct InvalidTransition {
    pub state: SessionState,
    pub event: SessionEvent,
}

/// Guards every state change so a session can never skip authentication.
#[derive(Debug, Clone)]
pub struct SessionStateMachine {
    state: SessionState,
}

impl Default for SessionStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionStateMachine {
    pub const fn new() -> Self {
        Self {
            state: SessionState::Connecting,
        }
    }

    pub const fn state(&self) -> SessionState {
        self.state
    }

    /// Permissions in force right now. Empty unless the session is active.
    pub const fn permissions(&self) -> PermissionSet {
        match self.state {
            SessionState::Active { permissions } => permissions,
            _ => PermissionSet::empty(),
        }
    }

    pub const fn is_closed(&self) -> bool {
        matches!(self.state, SessionState::Closed { .. })
    }

    pub fn apply(&mut self, event: SessionEvent) -> Result<SessionState, InvalidTransition> {
        let next = match (self.state, event) {
            (SessionState::Closed { .. }, _) => None,
            (_, SessionEvent::Closed { reason }) => Some(SessionState::Closed { reason }),
            (SessionState::Connecting, SessionEvent::Connected) => Some(SessionState::Handshaking),
            (SessionState::Handshaking, SessionEvent::HelloExchanged) => {
                Some(SessionState::Authenticating)
            }
            (SessionState::Authenticating, SessionEvent::Authorized { permissions })
                if permissions.allows(crate::Permission::ViewScreen) =>
            {
                Some(SessionState::Active { permissions })
            }
            (SessionState::Active { .. }, SessionEvent::PermissionsChanged { permissions }) => {
                Some(SessionState::Active { permissions })
            }
            _ => None,
        };

        match next {
            Some(state) => {
                self.state = state;
                Ok(state)
            }
            None => Err(InvalidTransition {
                state: self.state,
                event,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Permission;

    fn active_machine() -> SessionStateMachine {
        let mut machine = SessionStateMachine::new();
        machine.apply(SessionEvent::Connected).unwrap();
        machine.apply(SessionEvent::HelloExchanged).unwrap();
        machine
            .apply(SessionEvent::Authorized {
                permissions: PermissionSet::all(),
            })
            .unwrap();
        machine
    }

    #[test]
    fn happy_path_reaches_active() {
        let machine = active_machine();
        assert_eq!(machine.permissions(), PermissionSet::all());
    }

    #[test]
    fn cannot_authorize_before_hello() {
        let mut machine = SessionStateMachine::new();
        machine.apply(SessionEvent::Connected).unwrap();
        let result = machine.apply(SessionEvent::Authorized {
            permissions: PermissionSet::all(),
        });
        assert!(result.is_err());
        assert!(machine.permissions().is_empty());
    }

    #[test]
    fn authorization_without_view_permission_is_rejected() {
        let mut machine = SessionStateMachine::new();
        machine.apply(SessionEvent::Connected).unwrap();
        machine.apply(SessionEvent::HelloExchanged).unwrap();
        let result = machine.apply(SessionEvent::Authorized {
            permissions: PermissionSet::empty().with(Permission::ControlInput),
        });
        assert!(result.is_err());
    }

    #[test]
    fn closed_is_terminal() {
        let mut machine = active_machine();
        machine
            .apply(SessionEvent::Closed {
                reason: CloseReason::ViewerDisconnected,
            })
            .unwrap();
        assert!(machine.is_closed());
        assert!(machine.apply(SessionEvent::Connected).is_err());
        assert!(machine.permissions().is_empty());
    }

    #[test]
    fn permissions_can_change_while_active() {
        let mut machine = active_machine();
        machine
            .apply(SessionEvent::PermissionsChanged {
                permissions: PermissionSet::view_only(),
            })
            .unwrap();
        assert!(!machine.permissions().allows(Permission::ControlInput));
    }

    #[test]
    fn any_open_state_can_close() {
        let mut machine = SessionStateMachine::new();
        let state = machine
            .apply(SessionEvent::Closed {
                reason: CloseReason::NetworkLost,
            })
            .unwrap();
        assert_eq!(
            state,
            SessionState::Closed {
                reason: CloseReason::NetworkLost
            }
        );
    }
}
