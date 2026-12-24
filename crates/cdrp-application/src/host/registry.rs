//! Live host sessions, so the UI can list, change and end them.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use cdrp_domain::{
    AuthMethod, CloseReason, DeviceFingerprint, DeviceInfo, PermissionSet, SessionId,
};
use tokio::sync::watch;

use crate::ports::PeerConnection;

/// Read-only snapshot for the UI.
#[derive(Debug, Clone)]
pub struct ActiveSessionInfo {
    pub session_id: SessionId,
    pub viewer: DeviceInfo,
    pub method: AuthMethod,
    /// What the viewer may do now.
    pub permissions: PermissionSet,
    /// What its app can do at all: the most that it can ever get in this session.
    pub requested: PermissionSet,
    pub address: String,
    pub started_unix: u64,
}

pub(crate) struct SessionHandle {
    pub info: ActiveSessionInfo,
    pub connection: Arc<dyn PeerConnection>,
    pub permissions: watch::Sender<PermissionSet>,
    pub close: watch::Sender<Option<CloseReason>>,
}

#[derive(Default)]
pub(crate) struct SessionRegistry {
    sessions: Mutex<HashMap<SessionId, SessionHandle>>,
}

impl SessionRegistry {
    /// Returns `false` when as many sessions as may be are running already.
    #[must_use]
    pub(crate) fn insert(&self, handle: SessionHandle, most: usize) -> bool {
        let Ok(mut sessions) = self.sessions.lock() else {
            return false;
        };
        let has_room = sessions.len() < most;
        if has_room {
            sessions.insert(handle.info.session_id, handle);
        }
        has_room
    }

    pub(crate) fn remove(&self, id: &SessionId) {
        if let Ok(mut sessions) = self.sessions.lock() {
            sessions.remove(id);
        }
    }

    pub(crate) fn count(&self) -> usize {
        self.sessions.lock().map(|s| s.len()).unwrap_or(0)
    }

    /// Whoever came first is first.
    pub(crate) fn list(&self) -> Vec<ActiveSessionInfo> {
        self.sessions
            .lock()
            .map(|sessions| {
                let mut infos: Vec<ActiveSessionInfo> = sessions
                    .values()
                    .map(|handle| {
                        let mut info = handle.info.clone();
                        info.permissions = *handle.permissions.borrow();
                        info
                    })
                    .collect();
                infos.sort_by_key(|info| (info.started_unix, info.session_id.as_uuid()));
                infos
            })
            .unwrap_or_default()
    }

    /// The connection of a session, and what may be done there from now on.
    pub(crate) fn connection(
        &self,
        id: &SessionId,
    ) -> Option<(
        Arc<dyn PeerConnection>,
        DeviceInfo,
        watch::Receiver<PermissionSet>,
    )> {
        let sessions = self.sessions.lock().ok()?;
        let handle = sessions.get(id)?;
        Some((
            Arc::clone(&handle.connection),
            handle.info.viewer.clone(),
            handle.permissions.subscribe(),
        ))
    }

    pub(crate) fn close(&self, id: &SessionId, reason: CloseReason) -> bool {
        let Ok(sessions) = self.sessions.lock() else {
            return false;
        };
        sessions
            .get(id)
            .map(|handle| handle.close.send(Some(reason)).is_ok())
            .unwrap_or(false)
    }

    pub(crate) fn close_where(
        &self,
        reason: CloseReason,
        matches: impl Fn(&SessionHandle) -> bool,
    ) {
        if let Ok(sessions) = self.sessions.lock() {
            for handle in sessions.values().filter(|handle| matches(handle)) {
                let _ = handle.close.send(Some(reason));
            }
        }
    }

    pub(crate) fn close_device(&self, fingerprint: &DeviceFingerprint, reason: CloseReason) {
        self.close_where(reason, |handle| {
            handle.info.viewer.fingerprint == *fingerprint
        });
    }

    pub(crate) fn set_permissions(&self, id: &SessionId, permissions: PermissionSet) -> bool {
        let Ok(sessions) = self.sessions.lock() else {
            return false;
        };
        sessions
            .get(id)
            .map(|handle| {
                let permissions = permissions.intersect(handle.info.requested);
                handle.permissions.send_if_modified(|current| {
                    let changed = *current != permissions;
                    *current = permissions;
                    changed
                });
                true
            })
            .unwrap_or(false)
    }

    /// Applies a new cap to every session (e.g. clipboard switched off globally).
    pub(crate) fn cap_all(&self, cap: PermissionSet) {
        if let Ok(sessions) = self.sessions.lock() {
            for handle in sessions.values() {
                handle.permissions.send_if_modified(|current| {
                    let capped = current.intersect(cap);
                    let changed = capped != *current;
                    *current = capped;
                    changed
                });
            }
        }
    }
}
