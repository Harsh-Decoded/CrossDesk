//! Lets other programs read a file without stopping the clipboard thread.
//!
//! Windows runs a call from another program on the thread that gave the object away. A read waits
//! for the network. If the clipboard thread gave the files away, it would wait each time, and with
//! it every program that only wants to look at the clipboard.
//!
//! So another thread gives them away. It has no window messages (it belongs to the "multithreaded
//! apartment"), and Windows runs the calls for such threads on threads of its own. The clipboard
//! thread only hands on what it gets from there.

use std::thread;

use windows::Win32::Foundation::{E_OUTOFMEMORY, E_UNEXPECTED};
use windows::Win32::System::Com::Marshal::{CoMarshalInterface, CoUnmarshalInterface};
use windows::Win32::System::Com::{IStream, MSHCTX_LOCAL, MSHLFLAGS_NORMAL, STREAM_SEEK_SET};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Interface, Result, init_mta};

use super::content_stream::ContentStream;

/// Must be called once before the first file.
pub(super) fn prepare() -> Result<()> {
    // From now on, threads that say nothing else belong to the multithreaded apartment.
    init_mta()
}

/// Called on the clipboard thread. Does not wait for the network.
pub(super) fn read_elsewhere(content: ContentStream) -> Result<IStream> {
    let packing = thread::Builder::new().spawn(move || Parcel::pack(content))?;
    let parcel = packing.join().map_err(|_| E_UNEXPECTED)??;
    parcel.unpack()
}

/// How to reach an object of another thread, written into a piece of memory.
struct Parcel(IStream);

#[allow(unsafe_code)]
// SAFETY: a stream in memory belongs to no thread. One thread writes it, then another one reads it.
unsafe impl Send for Parcel {}

impl Parcel {
    fn pack(content: ContentStream) -> Result<Self> {
        let content: IStream = content.into();
        #[allow(unsafe_code)]
        // SAFETY: always allowed.
        let memory = unsafe { SHCreateMemStream(None) }.ok_or(E_OUTOFMEMORY)?;
        #[allow(unsafe_code)]
        // SAFETY: both objects live longer than the call, and `prepare` has started COM.
        unsafe {
            CoMarshalInterface(
                &memory,
                &IStream::IID,
                &content,
                // As for another program. Within a program, the clipboard thread would get the
                // object itself, and then its calls.
                MSHCTX_LOCAL.0 as u32,
                None,
                MSHLFLAGS_NORMAL.0 as u32,
            )?;
        }
        Ok(Self(memory))
    }

    fn unpack(self) -> Result<IStream> {
        #[allow(unsafe_code)]
        // SAFETY: `pack` wrote what is read here.
        unsafe {
            self.0.Seek(0, STREAM_SEEK_SET, None)?;
            CoUnmarshalInterface(&self.0)
        }
    }
}
