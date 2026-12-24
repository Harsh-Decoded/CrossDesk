//! The contents of one file, as a program reads them while it pastes.

use std::ffi::c_void;
use std::sync::Mutex;

use cdrp_application::ports::CopiedFileError;
use windows::Win32::Foundation::{
    E_NOTIMPL, ERROR_CONNECTION_ABORTED, ERROR_FILE_INVALID, ERROR_READ_FAULT, ERROR_TIMEOUT,
    S_FALSE, S_OK, STG_E_ACCESSDENIED, STG_E_INVALIDFUNCTION, STG_E_INVALIDPOINTER,
};
use windows::Win32::System::Com::{
    ISequentialStream_Impl, IStream, IStream_Impl, LOCKTYPE, STATFLAG, STATSTG, STGC, STGTY_STREAM,
    STREAM_SEEK, STREAM_SEEK_CUR, STREAM_SEEK_END, STREAM_SEEK_SET,
};
use windows::core::{Error, HRESULT, Ref, Result, implement_decl};

use crate::pasted_file::PastedFile;

pub(super) struct ContentStream {
    file: PastedFile,
    /// Where the next read begins.
    position: Mutex<u64>,
}

implement_decl! {
    impl ContentStream as pub(super) ContentStream_Impl: [IStream]
}

impl ContentStream {
    pub(super) fn new(file: PastedFile) -> Self {
        Self {
            file,
            position: Mutex::new(0),
        }
    }

    fn next(&self, length: usize) -> std::result::Result<Vec<u8>, CopiedFileError> {
        let position = self.position.lock();
        let mut position = position.map_err(|_| CopiedFileError::Unreadable)?;
        let bytes = self.file.read(*position, length)?;
        *position = position.saturating_add(bytes.len() as u64);
        Ok(bytes)
    }
}

/// File managers show the text that Windows has for the number.
fn code(error: CopiedFileError) -> HRESULT {
    let code = match error {
        // "The volume for a file has been externally altered so that the opened file is no longer
        // valid."
        CopiedFileError::Changed => ERROR_FILE_INVALID,
        // "The network connection was aborted by the local system." There is also a number for
        // "canceled by the user", but programs take that for their own Cancel and say nothing.
        CopiedFileError::Stopped => ERROR_CONNECTION_ABORTED,
        // "This operation returned because the timeout period expired."
        CopiedFileError::Silent => ERROR_TIMEOUT,
        // "The system cannot read from the specified device."
        CopiedFileError::Unreadable => ERROR_READ_FAULT,
    };
    code.to_hresult()
}

impl ISequentialStream_Impl for ContentStream_Impl {
    fn Read(&self, target: *mut c_void, wanted: u32, read: *mut u32) -> HRESULT {
        if target.is_null() {
            return STG_E_INVALIDPOINTER;
        }
        let (bytes, result) = match self.next(wanted as usize) {
            Ok(bytes) if bytes.len() < wanted as usize => (bytes, S_FALSE),
            Ok(bytes) => (bytes, S_OK),
            Err(error) => (Vec::new(), code(error)),
        };
        #[allow(unsafe_code)]
        // SAFETY: the caller has room for `wanted` bytes, and there are never more. It may leave
        // out `read`.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast(), bytes.len());
            if !read.is_null() {
                read.write(bytes.len() as u32);
            }
        }
        result
    }

    fn Write(&self, _: *const c_void, _: u32, _: *mut u32) -> HRESULT {
        STG_E_ACCESSDENIED
    }
}

impl IStream_Impl for ContentStream_Impl {
    fn Seek(&self, distance: i64, origin: STREAM_SEEK, new_position: *mut u64) -> Result<()> {
        let position = self.position.lock();
        let mut position = position.map_err(|_| Error::from(ERROR_READ_FAULT))?;
        let from = match origin {
            STREAM_SEEK_SET => 0,
            STREAM_SEEK_CUR => *position,
            STREAM_SEEK_END => self.file.size(),
            _ => return Err(STG_E_INVALIDFUNCTION.into()),
        };
        let to = from.checked_add_signed(distance);
        *position = to.ok_or(STG_E_INVALIDFUNCTION)?;
        if !new_position.is_null() {
            #[allow(unsafe_code)]
            // SAFETY: the caller may leave it out, and did not.
            unsafe {
                new_position.write(*position);
            }
        }
        Ok(())
    }

    /// The size. The name is left out, also when somebody asks for it: it is in the list.
    fn Stat(&self, target: *mut STATSTG, _: &STATFLAG) -> Result<()> {
        if target.is_null() {
            return Err(STG_E_INVALIDPOINTER.into());
        }
        let about = STATSTG {
            r#type: STGTY_STREAM.0 as u32,
            cbSize: self.file.size(),
            ..STATSTG::default()
        };
        #[allow(unsafe_code)]
        // SAFETY: the caller has room for it.
        unsafe {
            target.write(about);
        }
        Ok(())
    }

    // Programs that paste only read. The rest is what a file that cannot be changed answers.

    fn SetSize(&self, _: u64) -> Result<()> {
        Err(STG_E_ACCESSDENIED.into())
    }

    fn CopyTo(&self, _: Ref<'_, IStream>, _: u64, _: *mut u64, _: *mut u64) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Commit(&self, _: &STGC) -> Result<()> {
        Ok(())
    }

    fn Revert(&self) -> Result<()> {
        Ok(())
    }

    fn LockRegion(&self, _: u64, _: u64, _: &LOCKTYPE) -> Result<()> {
        Err(STG_E_INVALIDFUNCTION.into())
    }

    fn UnlockRegion(&self, _: u64, _: u64, _: u32) -> Result<()> {
        Err(STG_E_INVALIDFUNCTION.into())
    }

    fn Clone(&self) -> Result<IStream> {
        Err(E_NOTIMPL.into())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use async_trait::async_trait;
    use cdrp_application::CancellationToken;
    use cdrp_application::ports::{CopiedFileReader, CopiedFiles};
    use cdrp_domain::copied_files::{CopiedEntry, CopiedList, EntryKind};

    use super::*;

    struct EmptyFile(CopiedList);

    #[async_trait]
    impl CopiedFiles for EmptyFile {
        fn list(&self) -> &CopiedList {
            &self.0
        }

        async fn open(
            &self,
            _place: usize,
            _start: u64,
        ) -> std::result::Result<Box<dyn CopiedFileReader>, CopiedFileError> {
            Err(CopiedFileError::Changed)
        }
    }

    fn empty_file() -> Arc<EmptyFile> {
        let entry = CopiedEntry {
            name: "a.txt".to_owned(),
            folder: None,
            kind: EntryKind::File { size: 0 },
            modified: None,
        };
        Arc::new(EmptyFile(CopiedList::new(vec![entry]).unwrap()))
    }

    /// Only the other device knows whether the file is still empty.
    #[test]
    fn a_read_of_an_empty_file_is_not_answered_without_asking() {
        let mut runtime = tokio::runtime::Builder::new_multi_thread();
        let runtime = runtime.worker_threads(1).enable_time().build().unwrap();
        let stop = CancellationToken::new();
        stop.cancel();
        let file = PastedFile::open(empty_file(), 0, runtime.handle(), stop).unwrap();
        let stream: IStream = ContentStream::new(file).into();
        let mut buffer = [0u8; 4];
        let mut read = 9;
        #[allow(unsafe_code)]
        // SAFETY: there is room for 4 bytes.
        let result = unsafe { stream.Read(buffer.as_mut_ptr().cast(), 4, Some(&raw mut read)) };
        assert_eq!(result, ERROR_CONNECTION_ABORTED.to_hresult());
        assert_eq!(read, 0);
    }
}
