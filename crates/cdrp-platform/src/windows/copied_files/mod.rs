//! Files on the clipboard.
//!
//! Files of another device are "virtual files" here: a list on the clipboard, and contents that
//! Windows asks for when somebody pastes.

mod clipboard_thread;
mod content_stream;
mod copied_here;
mod data_object;
mod descriptor;
mod exclusive_clipboard;
mod format;
mod global_memory;
mod holder;
mod own_files;
mod worker_stream;

use std::sync::Arc;

use cdrp_application::CancellationToken;
use cdrp_application::ports::{
    CopiedFiles, CopiedHere, FileClipboardPort, OfferedFiles, SystemError,
};
use tokio::runtime::Handle;

use self::clipboard_thread::ClipboardThread;
use self::copied_here::CopiedHereReader;
use self::data_object::FilesObject;
use self::own_files::OfferId;
use super::screen_lock;

/// Make it once and keep it: it has a thread of its own.
pub(crate) fn file_clipboard(runtime: Handle) -> Result<Arc<dyn FileClipboardPort>, SystemError> {
    Ok(Arc::new(WindowsFileClipboard {
        thread: Arc::new(ClipboardThread::start()?),
        copied_here: CopiedHereReader::new()?,
        runtime,
    }))
}

struct WindowsFileClipboard {
    thread: Arc<ClipboardThread>,
    copied_here: CopiedHereReader,
    /// Runs the reading of files that are pasted.
    runtime: Handle,
}

impl FileClipboardPort for WindowsFileClipboard {
    fn copied_here(&self) -> Result<Option<CopiedHere>, SystemError> {
        self.copied_here.read()
    }

    fn offer(&self, files: Arc<dyn CopiedFiles>) -> Result<Box<dyn OfferedFiles>, SystemError> {
        // Made first: if the clipboard thread is slow and this gives up, dropping it takes the
        // files off again.
        let offered = Offered {
            id: OfferId::new(),
            stop: CancellationToken::new(),
            thread: Arc::clone(&self.thread),
        };
        let object = FilesObject::new(files, self.runtime.clone(), offered.stop.clone());
        if object.is_empty() {
            let reason = "Windows cannot take any of these files";
            return Err(SystemError::Other(reason.to_owned()));
        }
        self.thread
            .offer(offered.id, object, offered.stop.clone())?;
        Ok(Box::new(offered))
    }

    fn is_locked(&self) -> bool {
        screen_lock::is_locked()
    }
}

struct Offered {
    id: OfferId,
    /// Ends every paste.
    stop: CancellationToken,
    thread: Arc<ClipboardThread>,
}

impl OfferedFiles for Offered {
    fn is_on_clipboard(&self) -> bool {
        self.thread.is_on_clipboard(self.id)
    }

    fn withdraw(&self) {
        self.thread.withdraw(self.id);
    }
}

impl Drop for Offered {
    fn drop(&mut self) {
        self.stop.cancel();
        self.withdraw();
    }
}
