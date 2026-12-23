//! The kinds of data that programs can ask our object for.

use windows::Win32::Foundation::{DV_E_FORMATETC, DV_E_TYMED};
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, TYMED, TYMED_HGLOBAL, TYMED_ISTREAM,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::UI::Shell::{
    CFSTR_FILECONTENTS, CFSTR_FILEDESCRIPTORW, CFSTR_PREFERREDDROPEFFECT,
};
use windows::core::{PCWSTR, Result, w};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    /// Names, sizes and times of all files.
    List,
    /// One file. Which one is asked for is not part of the format.
    Contents,
    /// Copy, not move.
    DropEffect,
    /// Keeps the names out of the clipboard history (Win+V) and of the person's other computers.
    NotInHistory,
}

impl Format {
    pub(super) const ALL: [Self; 4] = [
        Self::List,
        Self::Contents,
        Self::DropEffect,
        Self::NotInHistory,
    ];

    /// An error with the reason, if there is nothing like that.
    pub(super) fn wanted(wanted: &FORMATETC) -> Result<Self> {
        let known = |format: &Self| format.number() == wanted.cfFormat;
        let format = Self::ALL.into_iter().find(known).ok_or(DV_E_FORMATETC)?;
        if wanted.tymed & format.medium().0 as u32 == 0 {
            return Err(DV_E_TYMED.into());
        }
        Ok(format)
    }

    pub(super) fn description(self) -> FORMATETC {
        FORMATETC {
            cfFormat: self.number(),
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: self.medium().0 as u32,
        }
    }

    fn medium(self) -> TYMED {
        match self {
            Self::Contents => TYMED_ISTREAM,
            Self::List | Self::DropEffect | Self::NotInHistory => TYMED_HGLOBAL,
        }
    }

    fn name(self) -> PCWSTR {
        match self {
            Self::List => CFSTR_FILEDESCRIPTORW,
            Self::Contents => CFSTR_FILECONTENTS,
            Self::DropEffect => CFSTR_PREFERREDDROPEFFECT,
            Self::NotInHistory => w!("ExcludeClipboardContentFromMonitorProcessing"),
        }
    }

    /// Windows gives each name a number when somebody uses it first, and the same one after that.
    fn number(self) -> u16 {
        #[allow(unsafe_code)]
        // SAFETY: the names are constants with a zero at the end.
        let number = unsafe { RegisterClipboardFormatW(self.name()) };
        // They end at 0xFFFF.
        number as u16
    }
}
