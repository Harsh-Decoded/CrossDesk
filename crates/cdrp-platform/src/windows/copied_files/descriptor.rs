//! The list of files as Windows wants it on the clipboard: `CFSTR_FILEDESCRIPTORW`.

use cdrp_domain::copied_files::EntryKind;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
use windows::Win32::UI::Shell::{
    FD_ATTRIBUTES, FD_FILESIZE, FD_PROGRESSUI, FD_WRITESTIME, FILEDESCRIPTORW,
};

use crate::virtual_files::VirtualFile;
use crate::windows::file_time;

/// How many there are, and then one description after the other.
pub(super) fn description_of(files: &[VirtualFile]) -> Vec<u8> {
    let count = files.len() as u32;
    let mut bytes = count.to_le_bytes().to_vec();
    bytes.reserve(files.len() * size_of::<FILEDESCRIPTORW>());
    for file in files {
        let descriptor = descriptor(file);
        #[allow(unsafe_code)]
        // SAFETY: the struct has no gaps (it is packed), so all of its bytes have a value.
        bytes.extend_from_slice(unsafe {
            std::slice::from_raw_parts(
                (&raw const descriptor).cast::<u8>(),
                size_of::<FILEDESCRIPTORW>(),
            )
        });
    }
    bytes
}

fn descriptor(file: &VirtualFile) -> FILEDESCRIPTORW {
    // `FD_PROGRESSUI` asks for a window that shows how far the paste is.
    let mut known = FD_ATTRIBUTES.0 | FD_PROGRESSUI.0;
    let mut descriptor = FILEDESCRIPTORW::default();
    match file.kind {
        EntryKind::Folder => descriptor.dwFileAttributes = FILE_ATTRIBUTE_DIRECTORY.0,
        EntryKind::File { size } => {
            known |= FD_FILESIZE.0;
            descriptor.dwFileAttributes = FILE_ATTRIBUTE_NORMAL.0;
            descriptor.nFileSizeHigh = (size >> 32) as u32;
            descriptor.nFileSizeLow = (size & u64::from(u32::MAX)) as u32;
        }
    }
    if let Some(time) = file.modified.and_then(file_time) {
        known |= FD_WRITESTIME.0;
        descriptor.ftLastWriteTime = time;
    }
    descriptor.dwFlags = known as u32;
    descriptor.cFileName = with_zero_at_end(&file.path);
    descriptor
}

/// `virtual_files` lets only paths through that fit.
fn with_zero_at_end(path: &str) -> [u16; 260] {
    let mut units = [0; 260];
    for (unit, place) in path.encode_utf16().zip(&mut units) {
        *place = unit;
    }
    units
}
