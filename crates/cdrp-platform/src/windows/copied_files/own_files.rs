//! What is ours on the clipboard. All of this happens on the clipboard thread.
//!
//! OLE is the part of Windows that shares objects through the clipboard. Other programs get no copy
//! of the files: they ask our object, on the thread that put it there.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::Foundation::{CLIPBRD_E_CANT_OPEN, S_OK};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{OleInitialize, OleSetClipboard, OleUninitialize};
use windows::core::{ComObject, HRESULT, Interface, Result};

use super::data_object::FilesObject;
use super::exclusive_clipboard::{Busy, ClipboardWindow};

/// Tells one offer from the next, so that an old one does not take the new one off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct OfferId(u64);

impl OfferId {
    pub(super) fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

pub(super) struct OwnFiles {
    /// What was put there last. Another program may have replaced it since.
    last: Option<(OfferId, IDataObject)>,
    window: ClipboardWindow,
    /// Below `last`, because it must end after it.
    _ole: Ole,
}

impl OwnFiles {
    pub(super) fn new() -> Result<Self> {
        Ok(Self {
            last: None,
            window: ClipboardWindow::new()?,
            _ole: Ole::start()?,
        })
    }

    pub(super) fn offer(
        &mut self,
        id: OfferId,
        files: &ComObject<FilesObject>,
    ) -> std::result::Result<Result<()>, Busy> {
        let object: IDataObject = files.to_interface();
        #[allow(unsafe_code)]
        // SAFETY: this thread has started OLE, which keeps the object as long as it needs it.
        let result = unsafe { OleSetClipboard(&object) };
        match &result {
            Ok(()) => self.last = Some((id, object)),
            Err(error) if error.code() == CLIPBRD_E_CANT_OPEN => return Err(Busy),
            Err(_) => {}
        }
        Ok(result)
    }

    pub(super) fn is_on_clipboard(&self, id: OfferId) -> bool {
        let last = self.last.as_ref().filter(|(last, _)| *last == id);
        last.is_some_and(|(_, object)| is_on_clipboard(object))
    }

    /// Empties the clipboard if these files are on it. Pastes that run go on: the programs that
    /// paste have the object, too.
    pub(super) fn withdraw(&mut self, id: OfferId) -> std::result::Result<(), Busy> {
        if let Some((_, object)) = self.last.as_ref().filter(|(last, _)| *last == id) {
            // Kept open: nobody can put something else there between the look and the emptying.
            let clipboard = self.window.open_clipboard()?;
            if is_on_clipboard(object) {
                clipboard.empty();
            }
            drop(clipboard);
            self.last = None;
        }
        Ok(())
    }
}

struct Ole;

impl Ole {
    fn start() -> Result<Self> {
        #[allow(unsafe_code)]
        // SAFETY: it ends on the same thread, because `OwnFiles` cannot go to another one.
        unsafe { OleInitialize(None) }?;
        Ok(Self)
    }
}

impl Drop for Ole {
    fn drop(&mut self) {
        #[allow(unsafe_code)]
        // SAFETY: `start` began it.
        unsafe {
            OleUninitialize();
        }
    }
}

fn is_on_clipboard(object: &IDataObject) -> bool {
    // The function of the `windows` crate says yes every time: it takes S_FALSE for success.
    windows::core::link!("ole32.dll" "system" fn OleIsCurrentClipboard(object: *mut c_void) -> HRESULT);
    #[allow(unsafe_code)]
    // SAFETY: the object lives longer than the call.
    let answer = unsafe { OleIsCurrentClipboard(object.as_raw()) };
    answer == S_OK
}
