//! What is on the clipboard: an object that programs ask for the list and for the files.

use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cdrp_application::CancellationToken;
use cdrp_application::ports::CopiedFiles;
use tokio::runtime::Handle;
use windows::Win32::Foundation::{
    DV_E_LINDEX, E_INVALIDARG, E_NOTIMPL, OLE_E_ADVISENOTSUPPORTED, S_OK,
};
use windows::Win32::System::Com::{
    DATADIR_GET, FORMATETC, IAdviseSink, IBindCtx, IDataObject, IDataObject_Impl, IEnumFORMATETC,
    IEnumSTATDATA, STGMEDIUM, STGMEDIUM_0, TYMED_ISTREAM,
};
use windows::Win32::System::Ole::DROPEFFECT_COPY;
use windows::Win32::UI::Shell::{
    IDataObjectAsyncCapability, IDataObjectAsyncCapability_Impl, SHCreateStdEnumFmtEtc,
};
use windows::core::{BOOL, HRESULT, Ref, Result, implement_decl};

use super::content_stream::ContentStream;
use super::descriptor::description_of;
use super::format::Format;
use super::global_memory::in_global_memory;
use super::worker_stream::read_elsewhere;
use crate::pasted_file::PastedFile;
use crate::virtual_files::{VirtualFile, virtual_files};

pub(super) struct FilesObject {
    files: Arc<dyn CopiedFiles>,
    /// What Windows gets to see of them. It asks for a file by its place in here.
    shown: Vec<VirtualFile>,
    runtime: Handle,
    /// Fires when nothing may be read any more.
    stop: CancellationToken,
    /// Whether Explorer may paste without stopping its window, and whether it does.
    in_background: AtomicBool,
    is_pasting: AtomicBool,
}

implement_decl! {
    impl FilesObject as pub(super) FilesObject_Impl: [IDataObject, IDataObjectAsyncCapability]
}

impl FilesObject {
    pub(super) fn new(
        files: Arc<dyn CopiedFiles>,
        runtime: Handle,
        stop: CancellationToken,
    ) -> Self {
        let shown = virtual_files(files.list());
        let left_out = files.list().entries().len().saturating_sub(shown.len());
        if left_out > 0 {
            tracing::warn!(left_out, "Windows cannot take some of the copied files");
        }
        Self {
            files,
            shown,
            runtime,
            stop,
            in_background: AtomicBool::new(true),
            is_pasting: AtomicBool::new(false),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    fn contents(&self, index: i32) -> Result<STGMEDIUM> {
        // Programs that take everything there is, and Windows itself when a program ends, ask for
        // -1. That is no file, and nobody pastes then.
        let index = usize::try_from(index).map_err(|_| DV_E_LINDEX)?;
        let shown = self.shown.get(index).ok_or(DV_E_LINDEX)?;
        let (files, stop) = (Arc::clone(&self.files), self.stop.clone());
        // Nor can folders be read.
        let file = PastedFile::open(files, shown.place, &self.runtime, stop).ok_or(DV_E_LINDEX)?;
        let stream = read_elsewhere(ContentStream::new(file))?;
        Ok(STGMEDIUM {
            tymed: TYMED_ISTREAM.0 as u32,
            u: STGMEDIUM_0 {
                pstm: ManuallyDrop::new(Some(stream)),
            },
            pUnkForRelease: ManuallyDrop::new(None),
        })
    }
}

impl IDataObject_Impl for FilesObject_Impl {
    fn GetData(&self, wanted: *const FORMATETC) -> Result<STGMEDIUM> {
        #[allow(unsafe_code)]
        // SAFETY: valid, if it is not null.
        let wanted = unsafe { wanted.as_ref() }.ok_or(E_INVALIDARG)?;
        match Format::wanted(wanted)? {
            Format::List => in_global_memory(&description_of(&self.shown)),
            Format::Contents => self.contents(wanted.lindex),
            Format::DropEffect => in_global_memory(&DROPEFFECT_COPY.0.to_le_bytes()),
            Format::NotInHistory => in_global_memory(&[0; 4]),
        }
    }

    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn QueryGetData(&self, wanted: *const FORMATETC) -> HRESULT {
        #[allow(unsafe_code)]
        // SAFETY: valid, if it is not null.
        match unsafe { wanted.as_ref() }.map(Format::wanted) {
            Some(Ok(_)) => S_OK,
            Some(Err(error)) => error.code(),
            None => E_INVALIDARG,
        }
    }

    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, same: *mut FORMATETC) -> HRESULT {
        if !same.is_null() {
            #[allow(unsafe_code)]
            // SAFETY: the caller has room for it. It wants to find this also when the answer is no.
            unsafe {
                (&raw mut (*same).ptd).write(std::ptr::null_mut());
            }
        }
        E_NOTIMPL
    }

    /// Explorer writes down here how the paste went. Nobody needs it.
    fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn EnumFormatEtc(&self, direction: u32) -> Result<IEnumFORMATETC> {
        if direction != DATADIR_GET.0 as u32 {
            return Err(E_NOTIMPL.into());
        }
        #[allow(unsafe_code)]
        // SAFETY: Windows makes a copy of the formats.
        unsafe {
            SHCreateStdEnumFmtEtc(&Format::ALL.map(Format::description))
        }
    }

    // The list never changes, so there is nothing to tell anybody later.

    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<'_, IAdviseSink>) -> Result<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn DUnadvise(&self, _: u32) -> Result<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
}

/// Lets Explorer read in the background, so that its window can be used during a long paste.
impl IDataObjectAsyncCapability_Impl for FilesObject_Impl {
    fn SetAsyncMode(&self, on: BOOL) -> Result<()> {
        self.in_background.store(on.as_bool(), Ordering::Relaxed);
        Ok(())
    }

    fn GetAsyncMode(&self) -> Result<BOOL> {
        Ok(self.in_background.load(Ordering::Relaxed).into())
    }

    fn StartOperation(&self, _: Ref<'_, IBindCtx>) -> Result<()> {
        self.is_pasting.store(true, Ordering::Relaxed);
        Ok(())
    }

    fn InOperation(&self) -> Result<BOOL> {
        Ok(self.is_pasting.load(Ordering::Relaxed).into())
    }

    fn EndOperation(&self, _: HRESULT, _: Ref<'_, IBindCtx>, _: u32) -> Result<()> {
        self.is_pasting.store(false, Ordering::Relaxed);
        Ok(())
    }
}
