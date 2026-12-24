//! Memory that can be given to another program.

use std::mem::ManuallyDrop;

use windows::Win32::Foundation::GlobalFree;
use windows::Win32::System::Com::{STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::core::{Error, Result};

/// A copy of `bytes`. Who gets it also frees it.
pub(super) fn in_global_memory(bytes: &[u8]) -> Result<STGMEDIUM> {
    #[allow(unsafe_code)]
    // SAFETY: the memory is as long as `bytes`, and locked while it is written.
    let memory = unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let target = GlobalLock(memory);
        if target.is_null() {
            let error = Error::from_thread();
            let _ = GlobalFree(Some(memory));
            return Err(error);
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast(), bytes.len());
        // Its "error" says that nobody else has locked it.
        let _ = GlobalUnlock(memory);
        memory
    };
    Ok(STGMEDIUM {
        tymed: TYMED_HGLOBAL.0 as u32,
        u: STGMEDIUM_0 { hGlobal: memory },
        pUnkForRelease: ManuallyDrop::new(None),
    })
}
