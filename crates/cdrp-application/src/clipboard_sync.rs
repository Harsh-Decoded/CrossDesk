//! Two-way clipboard sync shared by host and viewer.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use cdrp_domain::clipboard::{ClipboardLoopGuard, ClipboardText};
use cdrp_protocol::pb;
use cdrp_protocol::pb::control_message::Body;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::ports::ClipboardPort;

const POLL_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Clone)]
pub(crate) struct ClipboardSync {
    clipboard: Arc<dyn ClipboardPort>,
    guard: Arc<Mutex<ClipboardLoopGuard>>,
}

impl ClipboardSync {
    pub(crate) fn new(clipboard: Arc<dyn ClipboardPort>) -> Self {
        Self {
            clipboard,
            guard: Arc::new(Mutex::new(ClipboardLoopGuard::new())),
        }
    }

    /// Writes text received from the peer into the local clipboard.
    pub(crate) async fn apply_remote(&self, text: String) {
        let Ok(text) = ClipboardText::new(&text) else {
            return;
        };
        if let Ok(mut guard) = self.guard.lock() {
            guard.remember_applied(&text);
        }
        let clipboard = Arc::clone(&self.clipboard);
        let native = text.to_native();
        let result = tokio::task::spawn_blocking(move || clipboard.write_text(&native)).await;
        if !matches!(result, Ok(Ok(()))) {
            tracing::warn!("could not write remote text to the local clipboard");
        }
    }

    /// Sends local clipboard changes while `is_allowed` returns true.
    pub(crate) async fn watch_local(
        self,
        outgoing: mpsc::Sender<Body>,
        is_allowed: impl Fn() -> bool + Send,
        cancel: CancellationToken,
    ) {
        // Content already on the clipboard before the session started is not shared.
        if let Some(text) = self.read_local().await
            && let Ok(mut guard) = self.guard.lock()
        {
            guard.remember_applied(&text);
        }
        loop {
            tokio::select! {
                () = cancel.cancelled() => return,
                () = tokio::time::sleep(POLL_INTERVAL) => {}
            }
            let Some(text) = self.read_local().await else {
                continue;
            };
            // Always remember the latest text, also while sharing is off, so text copied
            // during that time is not sent later when sharing is switched back on.
            let changed = self
                .guard
                .lock()
                .map(|mut guard| guard.should_send(&text))
                .unwrap_or(false);
            if changed && is_allowed() {
                let body = Body::Clipboard(pb::ClipboardUpdate {
                    text: text.into_string(),
                });
                if outgoing.send(body).await.is_err() {
                    return;
                }
            }
        }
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
