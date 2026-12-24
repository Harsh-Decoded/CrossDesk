//! Two-way clipboard sync shared by host and viewer.
//!
//! The clipboard is read only while the session may share it: a phone tells the person about every
//! read, or even asks.

use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cdrp_domain::clipboard::{ClipboardLoopGuard, ClipboardText};
use cdrp_domain::{Permission, PermissionSet};
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{StreamKind, pb};
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

use crate::copied_files::{FileSetup, FilesHere, Giver, LocalCopies, ReceivedList, Taker};
use crate::ports::{ClipboardPort, IncomingStream, SystemError};
use crate::sharing::Sharing;

const POLL_INTERVAL: Duration = Duration::from_millis(500);

type FileWork = Pin<Box<dyn Future<Output = ()> + Send>>;

/// The clipboard of this device in one session. Cheap to clone.
#[derive(Clone)]
pub(crate) struct ClipboardSync {
    shared: Arc<Shared>,
}

struct Shared {
    clipboard: Arc<dyn ClipboardPort>,
    guard: Mutex<ClipboardLoopGuard>,
    /// What the person on this side wants.
    switched_on: watch::Sender<bool>,
    sharing: Sharing,
    /// Counts everything that is copied here, files too.
    copies: Arc<AtomicU64>,
    /// The number of the last thing that was copied on the other side.
    ///
    /// Locked by whoever looks at the clipboard here or changes it. Otherwise something could look
    /// new that was replaced at the same moment.
    newest_from_there: tokio::sync::Mutex<u64>,
    giver: Option<Arc<Giver>>,
    taker: Option<Arc<Taker>>,
    /// Files here say nothing about the text on the clipboard.
    files_are_apart: bool,
}

impl ClipboardSync {
    pub(crate) fn new(
        clipboard: Arc<dyn ClipboardPort>,
        permissions: watch::Receiver<PermissionSet>,
        files: Option<FileSetup>,
    ) -> Self {
        let switched_on = watch::Sender::new(true);
        let copies: Arc<AtomicU64> = Arc::default();
        let sharing = Sharing::new(Permission::Clipboard, permissions, switched_on.subscribe());
        let files_are_apart = files
            .as_ref()
            .is_some_and(|files| files.ports.clipboard.is_apart_from_text());
        let (giver, taker) = files.map_or((None, None), |files| {
            files.start(
                sharing.needing(PermissionSet::copied_files()),
                Arc::clone(&copies),
            )
        });
        Self {
            shared: Arc::new(Shared {
                clipboard,
                guard: Mutex::new(ClipboardLoopGuard::new()),
                switched_on,
                sharing,
                copies,
                newest_from_there: tokio::sync::Mutex::default(),
                giver,
                taker,
                files_are_apart,
            }),
        }
    }

    pub(crate) fn switch(&self, on: bool) {
        self.shared.switched_on.send_replace(on);
    }

    /// Writes text received from the peer into the local clipboard. Returns whether it is there.
    pub(crate) async fn apply_remote(&self, update: pb::ClipboardUpdate) -> bool {
        let shared = &self.shared;
        let mut newest = shared.newest_from_there.lock().await;
        // Older versions do not count.
        if update.copy != 0 && !is_newer(&mut newest, update.copy) {
            return false;
        }
        if let Some(taker) = &shared.taker {
            taker.replace();
        }
        if !shared.sharing.is_on() {
            return false;
        }
        let Ok(text) = ClipboardText::new(&update.text) else {
            return false;
        };
        shared.remember(&text);
        let clipboard = Arc::clone(&shared.clipboard);
        let native = text.to_native();
        let result = tokio::task::spawn_blocking(move || clipboard.write_text(&native)).await;
        let written = matches!(result, Ok(Ok(())));
        if !written {
            tracing::warn!("could not write remote text to the local clipboard");
        }
        written
    }

    /// Puts files of the peer on the local clipboard.
    async fn apply_remote_files(&self, received: ReceivedList) {
        let shared = &self.shared;
        let Some(taker) = &shared.taker else {
            return;
        };
        let mut newest = shared.newest_from_there.lock().await;
        // Something else can have been copied while the list was on its way.
        if is_newer(&mut newest, received.copy) && taker.is_allowed() && taker.offer(received).await
        {
            shared.forget_text();
        }
    }

    /// What this device gives to the other one, if both can do that.
    pub(crate) fn giver(&self) -> Option<&Arc<Giver>> {
        self.shared.giver.as_ref()
    }

    /// Somebody pressed Cancel on the other side.
    pub(crate) fn paste_stopped(&self, stopped: pb::PasteStopped) {
        // What was copied there is what this side takes.
        match (stopped.mine, &self.shared.taker, &self.shared.giver) {
            (true, Some(taker), _) => taker.stop(stopped.copy),
            (false, _, Some(giver)) => giver.stop(stopped.copy),
            _ => {}
        }
    }

    /// Sends what is copied on this device, until the session is over.
    pub(crate) async fn watch_local(self, outgoing: mpsc::Sender<Body>, cancel: CancellationToken) {
        let shared = &self.shared;
        let mut files = shared.giver.clone().map(LocalCopies::new);
        let watching = async {
            while shared.sharing.until_on().await.is_ok() {
                tokio::select! {
                    biased;
                    ended = shared.sharing.until_off() => if ended.is_err() { return },
                    () = shared.send_changes(files.as_mut(), &outgoing) => return,
                }
                if let Some(files) = &mut files {
                    files.stop_giving();
                }
            }
        };
        cancel.run_until_cancelled(watching).await;
    }
}

/// The work for a stream of copied files. Gives the stream back if it is not one, or if this device
/// or the other one cannot do that.
pub(crate) fn file_work(
    sync: Option<&ClipboardSync>,
    stream: IncomingStream,
) -> Result<FileWork, IncomingStream> {
    let Some(sync) = sync else {
        return Err(stream);
    };
    let (giver, taker) = (&sync.shared.giver, &sync.shared.taker);
    match (stream, giver, taker) {
        (
            IncomingStream::Unidirectional {
                kind: StreamKind::CopiedFileList,
                recv,
            },
            _,
            Some(taker),
        ) => {
            let (sync, taker) = (sync.clone(), Arc::clone(taker));
            Ok(Box::pin(async move {
                if let Some(received) = taker.receive(recv).await {
                    sync.apply_remote_files(received).await;
                }
            }))
        }
        (
            IncomingStream::Bidirectional {
                kind: StreamKind::CopiedFile,
                send,
                recv,
            },
            Some(giver),
            _,
        ) => {
            let giver = Arc::clone(giver);
            Ok(Box::pin(async move { giver.serve(send, recv).await }))
        }
        (other, _, _) => Err(other),
    }
}

/// Remembers the number if it is newer.
fn is_newer(newest: &mut u64, copy: u64) -> bool {
    let is_newer = copy > *newest;
    if is_newer {
        *newest = copy;
    }
    is_newer
}

impl Shared {
    /// Ends when nobody takes the text any more.
    async fn send_changes(
        &self,
        mut files: Option<&mut LocalCopies>,
        outgoing: &mpsc::Sender<Body>,
    ) {
        // What was copied before, or while sharing was off, is not shared.
        while self.next_text(files.as_deref_mut()).await.is_err() {
            wait_for_next_look(files.as_deref()).await;
        }
        loop {
            wait_for_next_look(files.as_deref()).await;
            let Ok(Some(text)) = self.next_text(files.as_deref_mut()).await else {
                continue;
            };
            let body = Body::Clipboard(pb::ClipboardUpdate {
                text: text.into_string(),
                copy: self.copies.fetch_add(1, Ordering::Relaxed) + 1,
            });
            if outgoing.send(body).await.is_err() {
                return;
            }
        }
    }

    /// Looks at the clipboard once. Files are given to the other side here, text is returned if it
    /// is new.
    ///
    /// An error when nobody can tell whether files are there. Their paths could be there as text.
    async fn next_text(
        &self,
        files: Option<&mut LocalCopies>,
    ) -> Result<Option<ClipboardText>, SystemError> {
        let _turn = self.newest_from_there.lock().await;
        let files = match files {
            Some(files) => files.look().await?,
            None => FilesHere::None,
        };
        if self.files_are_apart && files != FilesHere::None {
            // The text can wait: it would take the place of the files on the other side.
            return Ok(None);
        }
        if files == FilesHere::New {
            // So that the clipboard knows their paths when only these are left there.
            self.read_local().await;
        }
        if files != FilesHere::None {
            // The same text again is something new after this.
            self.forget_text();
            return Ok(None);
        }
        let text = self.read_local().await;
        Ok(text.filter(|text| self.is_new(text)))
    }

    fn remember(&self, text: &ClipboardText) {
        if let Ok(mut guard) = self.guard.lock() {
            guard.remember_applied(text);
        }
    }

    /// Files took the place of the text on the clipboard here.
    fn forget_text(&self) {
        if self.files_are_apart {
            return;
        }
        if let Ok(mut guard) = self.guard.lock() {
            *guard = ClipboardLoopGuard::new();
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

async fn wait_for_next_look(files: Option<&LocalCopies>) {
    let person_came = async {
        match files {
            Some(files) => files.person_came().await,
            None => std::future::pending().await,
        }
    };
    tokio::select! {
        () = tokio::time::sleep(POLL_INTERVAL) => {}
        () = person_came => {}
    }
}

#[cfg(test)]
mod tests {
    use tokio::task::JoinHandle;

    use super::*;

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
        let sync = ClipboardSync::new(phone.clone(), receiver, None);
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

    fn from_there(text: &str, copy: u64) -> pb::ClipboardUpdate {
        pb::ClipboardUpdate {
            text: text.to_owned(),
            copy,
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
        assert!(rig.sync.apply_remote(from_there("hello", 0)).await);
        rig.a_while().await;
        assert!(rig.sent().is_empty());

        rig.sync.switch(false);
        assert!(!rig.sync.apply_remote(from_there("not wanted", 0)).await);
        assert_eq!(rig.phone.text.lock().unwrap().as_deref(), Some("hello"));
    }

    /// Files and text travel on different streams, so an old text can arrive after a newer copy.
    #[tokio::test(start_paused = true)]
    async fn text_that_comes_late_does_not_replace_something_newer() {
        let rig = start(PermissionSet::all(), true);
        assert!(rig.sync.apply_remote(from_there("newer", 2)).await);
        assert!(!rig.sync.apply_remote(from_there("older", 1)).await);
        assert_eq!(rig.phone.text.lock().unwrap().as_deref(), Some("newer"));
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
