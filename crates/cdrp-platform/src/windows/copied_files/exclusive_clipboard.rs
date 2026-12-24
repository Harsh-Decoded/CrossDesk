//! The clipboard, while no other program can change it.

use windows::Win32::Foundation::{HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
};
use windows::core::{Result, w};

/// Another program has the clipboard open. That is over quickly, as a rule.
pub(super) struct Busy;

/// A window that nobody sees. Windows keeps programs apart by their windows: two that open the
/// clipboard without one can have it open at the same time.
pub(super) struct ClipboardWindow(HWND);

impl ClipboardWindow {
    pub(super) fn new() -> Result<Self> {
        #[allow(unsafe_code)]
        // SAFETY: "STATIC" is a kind of window that every program has. `Drop` ends it, on the same
        // thread, because a window cannot go to another one.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }?;
        Ok(Self(window))
    }

    pub(super) fn open_clipboard(&self) -> std::result::Result<ExclusiveClipboard<'_>, Busy> {
        #[allow(unsafe_code)]
        // SAFETY: the window exists. Dropping the result closes the clipboard.
        let opened = unsafe { OpenClipboard(Some(self.0)) };
        opened
            .map(|()| ExclusiveClipboard { _window: self })
            .map_err(|_| Busy)
    }
}

impl Drop for ClipboardWindow {
    fn drop(&mut self) {
        #[allow(unsafe_code)]
        // SAFETY: `new` made it on this thread.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

pub(super) struct ExclusiveClipboard<'a> {
    _window: &'a ClipboardWindow,
}

impl ExclusiveClipboard<'_> {
    pub(super) fn empty(&self) {
        #[allow(unsafe_code)]
        // SAFETY: the clipboard is open.
        if let Err(error) = unsafe { EmptyClipboard() } {
            tracing::warn!(%error, "files could not be taken off the clipboard");
        }
    }

    /// The first 32 bits of what is there in this format. That is enough for the number of a
    /// window: Windows uses no more, so that programs of 32 and 64 bits understand each other.
    pub(super) fn number(&self, format: u32) -> Option<u32> {
        #[allow(unsafe_code)]
        // SAFETY: the clipboard is open, so nobody frees the memory. It is locked and long enough
        // when it is read. Any four bytes are a number.
        unsafe {
            let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
            if GlobalSize(memory) < size_of::<u32>() {
                return None;
            }
            let start = GlobalLock(memory).cast::<u32>();
            if start.is_null() {
                return None;
            }
            let number = start.read_unaligned();
            // Its "error" says that nobody else has locked it.
            let _ = GlobalUnlock(memory);
            Some(number)
        }
    }
}

impl Drop for ExclusiveClipboard<'_> {
    fn drop(&mut self) {
        #[allow(unsafe_code)]
        // SAFETY: this thread has it open.
        let _ = unsafe { CloseClipboard() };
    }
}
