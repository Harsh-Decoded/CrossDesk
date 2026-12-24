//! Who holds the files that are on the clipboard.
//!
//! File managers copy with OLE. It leaves the files with the program and asks for them when somebody
//! wants to know more. Before such a program ends, it hands its files over: OLE writes everything on
//! the clipboard, so that they can still be pasted. Windows counts that as a change, just like a new
//! copy. But nobody copied anything, and files that were copied before a visit must stay here.

use windows::Win32::Foundation::HWND;
use windows::Win32::System::DataExchange::{GetClipboardOwner, RegisterClipboardFormatW};
use windows::Win32::UI::WindowsAndMessaging::{IsHungAppWindow, IsWindow};
use windows::core::w;

use super::exclusive_clipboard::ExclusiveClipboard;

pub(super) struct Holder {
    /// The window that emptied the clipboard, which is how every copy begins. `None` when it is
    /// gone, and for programs that name no window. It is a number here, because a `HWND` cannot go
    /// to another thread.
    window: Option<usize>,
    /// `None` for programs that copy without OLE.
    ole: Option<Ole>,
}

#[derive(PartialEq, Eq)]
enum Ole {
    /// The program still has the files.
    Asks,
    HandedOver,
}

impl Holder {
    pub(super) fn of(clipboard: &ExclusiveClipboard<'_>) -> Self {
        Self {
            window: window_of_holder().map(|window| window.0.addr()),
            ole: Ole::on(clipboard),
        }
    }

    /// Whether the program from `before` only let go of its files. If not, somebody copied again.
    pub(super) fn let_go_since(&self, before: &Self) -> bool {
        let handed_over = before.ole == Some(Ole::Asks) && self.ole == Some(Ole::HandedOver);
        match (before.window, self.window) {
            // Somebody else copied and ended at once.
            (Some(before), None) if is_open(before) => false,
            // The program ended. If it crashed, it could not hand anything over.
            (Some(_), None) => handed_over || self.ole == before.ole,
            (Some(before), Some(now)) => handed_over && now == before,
            (None, _) => false,
        }
    }
}

/// Whether the program with the files answers nobody. Asking it for them would take half a minute,
/// and no other program could copy during that time.
pub(super) fn is_stuck() -> bool {
    #[allow(unsafe_code)]
    // SAFETY: allowed for every window, also for one that is gone.
    window_of_holder().is_some_and(|window| unsafe { IsHungAppWindow(window) }.as_bool())
}

fn window_of_holder() -> Option<HWND> {
    #[allow(unsafe_code)]
    // SAFETY: always allowed.
    unsafe { GetClipboardOwner() }.ok()
}

fn is_open(window: usize) -> bool {
    let window = HWND(std::ptr::without_provenance_mut(window));
    #[allow(unsafe_code)]
    // SAFETY: allowed for every number.
    unsafe { IsWindow(Some(window)) }.as_bool()
}

impl Ole {
    /// In this format OLE keeps the number of its window, and zero when everything is handed over.
    /// Microsoft does not describe it. The tests of Wine expect it too, and they also run on
    /// Windows.
    fn on(clipboard: &ExclusiveClipboard<'_>) -> Option<Self> {
        #[allow(unsafe_code)]
        // SAFETY: the name is a constant with a zero at the end.
        let format = unsafe { RegisterClipboardFormatW(w!("DataObject")) };
        clipboard.number(format).map(|window| match window {
            0 => Self::HandedOver,
            _ => Self::Asks,
        })
    }
}
