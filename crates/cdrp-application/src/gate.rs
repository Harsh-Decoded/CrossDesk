//! Whether something may be shared right now.

use cdrp_domain::PermissionSet;
use tokio::sync::watch;

/// The session is over, so nothing can be shared any more.
pub(crate) struct SessionOver;

/// Open while the host allows everything that is needed, and the person on this side wants it.
#[derive(Clone)]
pub(crate) struct Gate {
    pub needed: PermissionSet,
    /// What the host allows in this session.
    pub permissions: watch::Receiver<PermissionSet>,
    /// What the person on this side wants.
    pub switched_on: watch::Receiver<bool>,
}

impl Gate {
    pub(crate) fn is_allowed(&self) -> bool {
        self.permissions.borrow().allows_all(self.needed)
    }

    pub(crate) fn is_switched_on(&self) -> bool {
        *self.switched_on.borrow()
    }

    pub(crate) fn is_open(&self) -> bool {
        self.is_allowed() && self.is_switched_on()
    }

    pub(crate) async fn until_open(&self) -> Result<(), SessionOver> {
        let mut permissions = self.permissions.clone();
        let mut switched_on = self.switched_on.clone();
        while !self.is_open() {
            let allowed = permissions.wait_for(|now| now.allows_all(self.needed));
            allowed.await.map_err(|_| SessionOver)?;
            let on = switched_on.wait_for(|on| *on);
            on.await.map_err(|_| SessionOver)?;
        }
        Ok(())
    }

    pub(crate) async fn until_closed(&self) -> Result<(), SessionOver> {
        let mut permissions = self.permissions.clone();
        let mut switched_on = self.switched_on.clone();
        let closed = tokio::select! {
            closed = permissions.wait_for(|now| !now.allows_all(self.needed)) => closed.is_ok(),
            closed = switched_on.wait_for(|on| !on) => closed.is_ok(),
        };
        if closed { Ok(()) } else { Err(SessionOver) }
    }
}
