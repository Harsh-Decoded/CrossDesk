//! What the clipboard looks like, for the message of a test that fails. There are no paths in it.

use windows::Win32::Foundation::{HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardFormatNameW,
    GetClipboardOwner, GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW,
};
use windows::Win32::UI::WindowsAndMessaging::IsWindow;
use windows::core::w;

use crate::another_program::{copy_of, once_it_is_free};
use crate::window;

pub fn report() -> String {
    let changes = unsafe { GetClipboardSequenceNumber() };
    once_it_is_free(|| unsafe { OpenClipboard(Some(window())) });
    let owner = unsafe { GetClipboardOwner() }.ok();
    let report = format!(
        "changes: {changes}, owner: {}, window of OLE: {}, formats: {:?}",
        owner.map_or_else(|| "none".to_owned(), about),
        ole_window().map_or_else(|| "none".to_owned(), about),
        formats(),
    );
    unsafe { CloseClipboard() }.unwrap();
    report
}

fn about(window: HWND) -> String {
    let is_there = unsafe { IsWindow(Some(window)) }.as_bool();
    format!("{window:?} (there: {is_there})")
}

/// OLE writes down its window here, and zero when the program handed its files over.
fn ole_window() -> Option<HWND> {
    let format = unsafe { RegisterClipboardFormatW(w!("DataObject")) };
    let data = unsafe { GetClipboardData(format) }.ok()?;
    let bytes = copy_of(HGLOBAL(data.0));
    let window = u32::from_le_bytes(*bytes.first_chunk().unwrap());
    Some(HWND(window as usize as *mut _))
}

/// Names of formats, and numbers for those that Windows itself has.
fn formats() -> Vec<String> {
    let next = |format: &u32| Some(unsafe { EnumClipboardFormats(*format) });
    let formats = std::iter::successors(next(&0), next);
    let formats = formats.take_while(|format| *format != 0);
    formats.map(name_of).collect()
}

fn name_of(format: u32) -> String {
    let mut name = [0; 100];
    let length = unsafe { GetClipboardFormatNameW(format, &mut name) } as usize;
    match length {
        0 => format.to_string(),
        _ => String::from_utf16_lossy(&name[..length]),
    }
}
