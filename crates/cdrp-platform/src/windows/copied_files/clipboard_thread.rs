//! The thread that puts our files on the clipboard and takes them off again.
//!
//! It has to look at its window messages all the time, because the questions of other programs
//! about our files come with them.

use std::collections::VecDeque;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use cdrp_application::CancellationToken;
use cdrp_application::ports::SystemError;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::{GetCurrentThreadId, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
    PeekMessageW, PostThreadMessageW, QS_ALLINPUT, WM_NULL,
};
use windows::core::ComObject;

use super::data_object::FilesObject;
use super::exclusive_clipboard::Busy;
use super::own_files::{OfferId, OwnFiles};
use super::worker_stream;

/// How long others wait for this thread. Usually it answers at once.
const LONGEST_WAIT: Duration = Duration::from_secs(3);

/// Milliseconds until the next try when another program has the clipboard open.
const NEXT_TRY_MS: u32 = 50;

enum Request {
    Offer(Offer),
    IsOnClipboard(OfferId, mpsc::Sender<bool>),
    Withdraw(OfferId),
    Quit,
}

struct Offer {
    id: OfferId,
    files: ComObject<FilesObject>,
    /// Fires when nobody wants the offer any more.
    stop: CancellationToken,
    answer: mpsc::Sender<windows::core::Result<()>>,
}

/// Dropping it ends the thread.
pub(super) struct ClipboardThread {
    requests: mpsc::Sender<Request>,
    thread_id: u32,
}

impl ClipboardThread {
    pub(super) fn start() -> Result<Self, SystemError> {
        let (requests, inbox) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        thread::Builder::new()
            .name("files on the clipboard".to_owned())
            .spawn(move || run(&inbox, &ready))
            .map_err(other)?;
        let thread_id = started.recv_timeout(LONGEST_WAIT).map_err(other)?;
        Ok(Self {
            requests,
            thread_id: thread_id.map_err(other)?,
        })
    }

    /// Puts files on the clipboard, unless `stop` fires before.
    pub(super) fn offer(
        &self,
        id: OfferId,
        files: FilesObject,
        stop: CancellationToken,
    ) -> Result<(), SystemError> {
        let (answer, answered) = mpsc::channel();
        self.ask(Request::Offer(Offer {
            id,
            files: ComObject::new(files),
            stop,
            answer,
        }));
        let result = answered.recv_timeout(LONGEST_WAIT);
        let result = result.map_err(|_| other("another program keeps the clipboard open"))?;
        result.map_err(other)
    }

    /// Whether these files are what somebody would paste now. No if the thread does not answer.
    pub(super) fn is_on_clipboard(&self, id: OfferId) -> bool {
        let (answer, answered) = mpsc::channel();
        self.ask(Request::IsOnClipboard(id, answer));
        answered.recv_timeout(LONGEST_WAIT).unwrap_or(false)
    }

    /// Takes these files off the clipboard, unless something newer is there. Does not wait for it,
    /// but what is asked later also happens later.
    pub(super) fn withdraw(&self, id: OfferId) {
        self.ask(Request::Withdraw(id));
    }

    fn ask(&self, request: Request) {
        // This and the message can only fail when the thread has ended. Then nothing of ours is on
        // the clipboard.
        let _ = self.requests.send(request);
        #[allow(unsafe_code)]
        // SAFETY: there is no pointer in the message. It only wakes the thread.
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_NULL, WPARAM(0), LPARAM(0)) };
    }
}

impl Drop for ClipboardThread {
    fn drop(&mut self) {
        self.ask(Request::Quit);
    }
}

fn other(error: impl std::fmt::Display) -> SystemError {
    SystemError::Other(error.to_string())
}

fn run(inbox: &mpsc::Receiver<Request>, ready: &mpsc::Sender<windows::core::Result<u32>>) {
    let own_files = worker_stream::prepare().and_then(|()| OwnFiles::new());
    #[allow(unsafe_code)]
    // SAFETY: always allowed.
    let thread_id = unsafe { GetCurrentThreadId() };
    match own_files {
        Ok(own_files) => {
            if ready.send(Ok(thread_id)).is_ok() {
                serve(own_files, inbox);
            }
        }
        Err(error) => {
            // If nobody waits any more, there is nobody to tell.
            let _ = ready.send(Err(error));
        }
    }
}

fn serve(mut own_files: OwnFiles, inbox: &mpsc::Receiver<Request>) {
    let mut waiting = VecDeque::new();
    loop {
        waiting.extend(inbox.try_iter());
        let done = match waiting.front() {
            None => {
                wait_for_message(INFINITE);
                dispatch_messages();
                continue;
            }
            Some(Request::Offer(offer)) => put_on_clipboard(&mut own_files, offer),
            Some(Request::IsOnClipboard(id, answer)) => {
                // If nobody waits for it any more, there is nobody to tell.
                let _ = answer.send(own_files.is_on_clipboard(*id));
                Ok(())
            }
            Some(Request::Withdraw(id)) => own_files.withdraw(*id),
            Some(Request::Quit) => return,
        };
        match done {
            Ok(()) => {
                waiting.pop_front();
            }
            Err(Busy) => {
                // Not a plain sleep: the other program may wait for an answer of this thread before
                // it closes the clipboard.
                wait_for_message(NEXT_TRY_MS);
                dispatch_messages();
            }
        }
    }
}

fn put_on_clipboard(own_files: &mut OwnFiles, offer: &Offer) -> Result<(), Busy> {
    if !offer.stop.is_cancelled() {
        let result = own_files.offer(offer.id, &offer.files)?;
        // If nobody waits for it any more, the next request takes the files off again.
        let _ = offer.answer.send(result);
    }
    Ok(())
}

fn wait_for_message(longest_ms: u32) {
    #[allow(unsafe_code)]
    // SAFETY: there are no handles to wait for, only messages.
    unsafe {
        MsgWaitForMultipleObjectsEx(None, longest_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }
}

fn dispatch_messages() {
    let mut message = MSG::default();
    #[allow(unsafe_code)]
    // SAFETY: `message` is filled before it is handed on.
    unsafe {
        while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&raw const message);
        }
    }
}
