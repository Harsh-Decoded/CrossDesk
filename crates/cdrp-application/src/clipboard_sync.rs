//! Two-way clipboard sync shared by host and viewer.
//!
//! The clipboard is read only while the session may share it: a phone tells the person about every
//! read, or even asks.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use cdrp_domain::clipboard::{ClipboardLoopGuard, ClipboardText};
use cdrp_domain::{Permission, PermissionSet};
use cdrp_protocol::pb;
use cdrp_protocol::pb::control_message::Body;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

use crate::ports::ClipboardPort;

const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// The session is over, so nothing can be shared any more.
struct SessionOver;

#[derive(Clone)]
pub(crate) struct ClipboardSync {
    clipboard: Arc<dyn ClipboardPort>,
    guard: Arc<Mutex<ClipboardLoopGuard>>,
    /// What the host allows in this session.
    permissions: watch::Receiver<PermissionSet>,
    /// What the person on this side wants.
    switched_on: Arc<watch::Sender<bool>>,
}

impl ClipboardSync {
    pub(crate) fn new(
        clipboard: Arc<dyn ClipboardPort>,
        permissions: watch::Receiver<PermissionSet>,
    ) -> Self {
        Self {
            clipboard,
            guard: Arc::new(Mutex::new(ClipboardLoopGuard::new())),
            permissions,
            switched_on: Arc::new(watch::Sender::new(true)),
        }
    }

    pub(crate) fn switch(&self, on: bool) {
        self.switched_on.send_replace(on);
    }

    /// Writes text received from the peer into the local clipboard. Returns whether it is there.
    pub(crate) async fn apply_remote(&self, text: String) -> bool {
        if !self.is_shared() {
            return false;
        }
        let Ok(text) = ClipboardText::new(&text) else {
            return false;
        };
        self.remember(&text);
        let clipboard = Arc::clone(&self.clipboard);
        let native = text.to_native();
        let result = tokio::task::spawn_blocking(move || clipboard.write_text(&native)).await;
        let written = matches!(result, Ok(Ok(())));
        if !written {
            tracing::warn!("could not write remote text to the local clipboard");
        }
        written
    }

    /// Sends what is copied on this device, until the session is over.
    pub(crate) async fn watch_local(self, outgoing: mpsc::Sender<Body>, cancel: CancellationToken) {
        let watching = async {
            while self.until_shared().await.is_ok() {
                tokio::select! {
                    biased;
                    ended = self.until_not_shared() => if ended.is_err() { return },
                    () = self.send_changes(&outgoing) => return,
                }
            }
        };
        cancel.run_until_cancelled(watching).await;
    }

    fn is_shared(&self) -> bool {
        self.permissions.borrow().allows(Permission::Clipboard) && *self.switched_on.borrow()
    }

    async fn until_shared(&self) -> Result<(), SessionOver> {
        let mut permissions = self.permissions.clone();
        let mut switched_on = self.switched_on.subscribe();
        while !self.is_shared() {
            let allowed = permissions.wait_for(|now| now.allows(Permission::Clipboard));
            allowed.await.map_err(|_| SessionOver)?;
            let on = switched_on.wait_for(|on| *on);
            on.await.map_err(|_| SessionOver)?;
        }
        Ok(())
    }

    async fn until_not_shared(&self) -> Result<(), SessionOver> {
        let mut permissions = self.permissions.clone();
        let mut switched_on = self.switched_on.subscribe();
        let ended = tokio::select! {
            ended = permissions.wait_for(|now| !now.allows(Permission::Clipboard)) => ended.is_ok(),
            ended = switched_on.wait_for(|on| !on) => ended.is_ok(),
        };
        if ended { Ok(()) } else { Err(SessionOver) }
    }

    /// Ends when nobody takes the text any more.
    async fn send_changes(&self, outgoing: &mpsc::Sender<Body>) {
        // What was copied before, or while sharing was off, is not shared.
        if let Some(text) = self.read_local().await {
            self.remember(&text);
        }
        loop {
            tokio::time::sleep(POLL_INTERVAL).await;
            let Some(text) = self.read_local().await else {
                continue;
            };
            if !self.is_new(&text) {
                continue;
            }
            let body = Body::Clipboard(pb::ClipboardUpdate {
                text: text.into_string(),
            });
            if outgoing.send(body).await.is_err() {
                return;
            }
        }
    }

    fn remember(&self, text: &ClipboardText) {
        if let Ok(mut guard) = self.guard.lock() {
            guard.remember_applied(text);
        }
    }

    fn is_new(&self, text: &ClipboardText) -> bool {
        self.guard
            .lock()
            .map(|mut guard| guard.should_send(text))
            .unwrap_or(false)
    }

    async fn read_local(&self) -> Option<ClipboardText> {
        let clipboard = Arc::clone(&self.clipboard);
        let text = tokio::task::spawn_blocking(move || clipboard.read_text())
            .await
            .ok()?
            .ok()??;
        ClipboardText::new(&text).ok()
    }
}

#[cfg(test)]
mod tests {
    use tokio::task::JoinHandle;

    use super::*;
    use crate::ports::SystemError;

    /// Long enough for several reads. The time of these tests is not real.
    const A_WHILE: Duration = Duration::from_secs(5);

    #[derive(Default)]
    struct Phone {
        text: Mutex<Option<String>>,
        reads: Mutex<u32>,
    }

    impl ClipboardPort for Phone {
        fn read_text(&self) -> Result<Option<String>, SystemError> {
            *self.reads.lock().unwrap() += 1;
            Ok(self.text.lock().unwrap().clone())
        }
        fn write_text(&self, text: &str) -> Result<(), SystemError> {
            *self.text.lock().unwrap() = Some(text.to_owned());
            Ok(())
        }
    }

    struct Rig {
        phone: Arc<Phone>,
        sync: ClipboardSync,
        permissions: watch::Sender<PermissionSet>,
        sent: mpsc::Receiver<Body>,
        task: JoinHandle<()>,
    }

    fn start(allowed: PermissionSet, switched_on: bool) -> Rig {
        let phone = Arc::new(Phone::default());
        let (permissions, receiver) = watch::channel(allowed);
        let sync = ClipboardSync::new(phone.clone(), receiver);
        sync.switch(switched_on);
        let (outgoing, sent) = mpsc::channel(8);
        let task = tokio::spawn(sync.clone().watch_local(outgoing, CancellationToken::new()));
        Rig {
            phone,
            sync,
            permissions,
            sent,
            task,
        }
    }

    impl Rig {
        async fn a_while(&self) {
            tokio::time::sleep(A_WHILE).await;
        }

        fn copy(&self, text: &str) {
            self.phone.write_text(text).unwrap();
        }

        fn reads(&self) -> u32 {
            *self.phone.reads.lock().unwrap()
        }

        /// Everything that was sent until now.
        fn sent(&mut self) -> Vec<String> {
            let mut texts = Vec::new();
            while let Ok(Body::Clipboard(update)) = self.sent.try_recv() {
                texts.push(update.text);
            }
            texts
        }
    }

    fn no_clipboard() -> PermissionSet {
        PermissionSet::all().without(Permission::Clipboard)
    }

    #[tokio::test(start_paused = true)]
    async fn the_clipboard_is_read_only_while_it_is_shared() {
        let rig = start(no_clipboard(), false);
        rig.a_while().await;
        rig.sync.switch(true);
        rig.a_while().await;
        rig.sync.switch(false);
        rig.permissions.send_replace(PermissionSet::all());
        rig.a_while().await;
        assert_eq!(rig.reads(), 0);

        rig.sync.switch(true);
        rig.a_while().await;
        assert!(rig.reads() > 5);

        rig.permissions.send_replace(no_clipboard());
        rig.a_while().await;
        let reads = rig.reads();
        rig.a_while().await;
        assert_eq!(rig.reads(), reads);
    }

    #[tokio::test(start_paused = true)]
    async fn only_text_copied_while_sharing_is_sent() {
        let mut rig = start(PermissionSet::all(), true);
        rig.copy("before the session");
        rig.a_while().await;
        rig.copy("one");
        rig.a_while().await;
        assert_eq!(rig.sent(), ["one"]);

        rig.sync.switch(false);
        rig.a_while().await;
        rig.copy("while it is off");
        rig.a_while().await;
        rig.sync.switch(true);
        rig.a_while().await;
        assert!(rig.sent().is_empty());

        rig.copy("two");
        rig.a_while().await;
        assert_eq!(rig.sent(), ["two"]);
    }

    #[tokio::test(start_paused = true)]
    async fn text_from_the_other_side_is_not_sent_back() {
        let mut rig = start(PermissionSet::all(), true);
        rig.a_while().await;
        assert!(rig.sync.apply_remote("hello".to_owned()).await);
        rig.a_while().await;
        assert!(rig.sent().is_empty());

        rig.sync.switch(false);
        assert!(!rig.sync.apply_remote("not wanted".to_owned()).await);
        assert_eq!(rig.phone.text.lock().unwrap().as_deref(), Some("hello"));
    }

    #[tokio::test(start_paused = true)]
    async fn another_right_that_changes_does_not_swallow_a_copy() {
        let mut rig = start(PermissionSet::all(), true);
        rig.a_while().await;
        rig.copy("one");
        let no_control = PermissionSet::all().without(Permission::ControlInput);
        rig.permissions.send_replace(no_control);
        rig.a_while().await;
        assert_eq!(rig.sent(), ["one"]);
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_is_read_after_the_session() {
        let rig = start(PermissionSet::all(), true);
        rig.a_while().await;
        drop(rig.permissions);
        rig.task.await.unwrap();
    }
}
