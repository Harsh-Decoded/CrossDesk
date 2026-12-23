//! Something that is shared only while the host allows it and a person switched it on.

use cdrp_domain::{Permission, PermissionSet};
use tokio::sync::watch;

/// The session is over, so nothing can be shared any more.
#[derive(Debug)]
pub(crate) struct SessionOver;

#[derive(Clone)]
pub(crate) struct Sharing {
    permission: Permission,
    /// What the host allows in this session.
    permissions: watch::Receiver<PermissionSet>,
    switched_on: watch::Receiver<bool>,
}

impl Sharing {
    pub(crate) const fn new(
        permission: Permission,
        permissions: watch::Receiver<PermissionSet>,
        switched_on: watch::Receiver<bool>,
    ) -> Self {
        Self {
            permission,
            permissions,
            switched_on,
        }
    }

    pub(crate) fn is_on(&self) -> bool {
        self.is_allowed() && *self.switched_on.borrow()
    }

    pub(crate) fn is_allowed(&self) -> bool {
        self.permissions.borrow().allows(self.permission)
    }

    pub(crate) async fn until_on(&self) -> Result<(), SessionOver> {
        let mut permissions = self.permissions.clone();
        let mut switched_on = self.switched_on.clone();
        while !self.is_on() {
            let allowed = permissions.wait_for(|now| now.allows(self.permission));
            allowed.await.map_err(|_| SessionOver)?;
            let on = switched_on.wait_for(|on| *on);
            on.await.map_err(|_| SessionOver)?;
        }
        Ok(())
    }

    pub(crate) async fn until_off(&self) -> Result<(), SessionOver> {
        let mut permissions = self.permissions.clone();
        let mut switched_on = self.switched_on.clone();
        let ended = tokio::select! {
            ended = permissions.wait_for(|now| !now.allows(self.permission)) => ended.is_ok(),
            ended = switched_on.wait_for(|on| !on) => ended.is_ok(),
        };
        if ended { Ok(()) } else { Err(SessionOver) }
    }
}
