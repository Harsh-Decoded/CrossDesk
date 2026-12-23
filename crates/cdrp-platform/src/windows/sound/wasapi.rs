//! The calls to WASAPI, the sound system of Windows, behind safe functions. All the unsafe code for
//! sound is in this file.
//!
//! Every object here belongs to the thread that made it: none of them can be sent to another one.
#![allow(unsafe_code)]

use std::time::Duration;

use cdrp_domain::sound::{CHANNELS, SAMPLE_RATE};
use windows::Win32::Foundation::{HANDLE, RPC_E_CHANGED_MODE, WAIT_FAILED};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioCaptureClient, IAudioClient, IAudioRenderClient,
    IAudioSessionControl, IAudioSessionControl2, IMMDevice, IMMDeviceEnumerator,
    MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW,
    WaitForSingleObject,
};
use windows::core::{Error, HSTRING, Interface, Owned, Result, w};

/// Windows has something new for a stream every 10 ms. A little more, so that a signal that never
/// comes only makes the sound later.
const LONGEST_WAIT: Duration = Duration::from_millis(20);

const SAMPLE_BYTES: usize = size_of::<i16>();

/// The format of [`cdrp_domain::sound`].
fn format() -> WAVEFORMATEX {
    let moment_bytes = CHANNELS * SAMPLE_BYTES;
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: CHANNELS as u16,
        nSamplesPerSec: SAMPLE_RATE,
        nAvgBytesPerSec: SAMPLE_RATE * moment_bytes as u32,
        nBlockAlign: moment_bytes as u16,
        wBitsPerSample: i16::BITS as u16,
        cbSize: 0,
    }
}

/// COM, which WASAPI needs, on this thread. The thread is used again by others, so it ends with this.
struct Com {
    is_ours: bool,
}

impl Com {
    fn start() -> Result<Self> {
        // SAFETY: only `Outputs` has a `Com`, and it stays on this thread. So the call that belongs
        // to this one, in `drop`, is made on the same thread.
        let started = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // Somebody left COM running here in its other mode. WASAPI works with both.
        if started == RPC_E_CHANGED_MODE {
            return Ok(Self { is_ours: false });
        }
        started.ok().map(|()| Self { is_ours: true })
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.is_ours {
            // SAFETY: belongs to the call in `start`. What was made with COM is gone by now, see
            // `Outputs`.
            unsafe { CoUninitialize() };
        }
    }
}

/// The sound outputs of this computer. All else here borrows from it, so it goes last.
pub(super) struct Outputs {
    // Dropped in this order: COM must be the last.
    all: IMMDeviceEnumerator,
    _com: Com,
}

impl Outputs {
    pub(super) fn new() -> Result<Self> {
        let com = Com::start()?;
        // SAFETY: COM runs on this thread.
        let all = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        Ok(Self { all, _com: com })
    }

    /// The standard output. `eRender` means loudspeakers and headphones, never a microphone.
    ///
    /// Of the three standards of Windows this is the one for ordinary programs. The settings of
    /// Windows change it together with the one for music and films; only calls can have another.
    fn standard(&self) -> Result<IMMDevice> {
        // SAFETY: a plain call that returns an object of its own.
        unsafe { self.all.GetDefaultAudioEndpoint(eRender, eConsole) }
    }
}

fn id_of(output: &IMMDevice) -> Result<HSTRING> {
    // SAFETY: Windows returns a text that ends with a zero. It is ours, so it is copied and then
    // freed, once.
    unsafe {
        let id = output.GetId()?;
        let copy = id.to_hstring();
        CoTaskMemFree(Some(id.as_ptr().cast()));
        Ok(copy)
    }
}

/// Hears everything that goes to the standard output.
pub(super) type Recording<'a> = Stream<'a, IAudioCaptureClient>;
/// Plays on the standard output, together with the other apps.
pub(super) type Playing<'a> = Stream<'a, IAudioRenderClient>;

/// Sound that runs from or to the output that was the standard one when it was opened.
pub(super) struct Stream<'a, Service> {
    service: Service,
    client: IAudioClient,
    /// Windows signals it when there is something to do.
    ready: Owned<HANDLE>,
    output_id: HSTRING,
    outputs: &'a Outputs,
}

impl<'a, Service: Interface> Stream<'a, Service> {
    /// Windows converts from and to the format of the device. Other apps keep using the device.
    fn prepare(outputs: &'a Outputs, more_flags: u32) -> Result<Self> {
        let output = outputs.standard()?;
        let output_id = id_of(&output)?;
        let flags = more_flags
            | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        // SAFETY: the format lives until `Initialize` returned. `ready` lives as long as `client`,
        // which signals it.
        unsafe {
            let client: IAudioClient = output.Activate(CLSCTX_ALL, None)?;
            // With events, both times must be 0: Windows chooses the buffer, about 20 ms.
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 0, 0, &format(), None)?;
            let ready = Owned::new(CreateEventW(None, false, false, None)?);
            client.SetEventHandle(*ready)?;
            Ok(Self {
                service: client.GetService()?,
                client,
                ready,
                output_id,
                outputs,
            })
        }
    }

    fn start(&self) -> Result<()> {
        // SAFETY: a plain call.
        unsafe { self.client.Start() }
    }

    /// Waits until there is something to do, but never long.
    pub(super) fn wait(&self) -> Result<()> {
        // SAFETY: the event is open as long as `self`.
        let waited = unsafe { WaitForSingleObject(*self.ready, LONGEST_WAIT.as_millis() as u32) };
        if waited == WAIT_FAILED {
            return Err(Error::from_thread());
        }
        Ok(())
    }

    pub(super) fn is_on_standard_output(&self) -> bool {
        let standard = self.outputs.standard().and_then(|output| id_of(&output));
        standard.is_ok_and(|id| id == self.output_id)
    }
}

impl<Service> Drop for Stream<'_, Service> {
    fn drop(&mut self) {
        // SAFETY: a plain call. It fails if the device is gone, and then nothing runs any more.
        let _ = unsafe { self.client.Stop() };
    }
}

impl<'a> Recording<'a> {
    pub(super) fn open(outputs: &'a Outputs) -> Result<Self> {
        let recording = Self::prepare(outputs, AUDCLNT_STREAMFLAGS_LOOPBACK)?;
        recording.start()?;
        Ok(recording)
    }

    /// Puts what was heard next into `samples`, or returns `false` if there is nothing yet.
    pub(super) fn next(&self, samples: &mut Vec<i16>) -> Result<bool> {
        let (mut data, mut moments, mut flags) = (std::ptr::null_mut(), 0, 0);
        // SAFETY: after `GetBuffer`, `data` is valid for so many moments until `ReleaseBuffer`. It is
        // copied before, byte by byte, because nothing is said about its alignment.
        unsafe {
            let service = &self.service;
            if service.GetNextPacketSize()? == 0 {
                return Ok(false);
            }
            service.GetBuffer(&raw mut data, &raw mut moments, &raw mut flags, None, None)?;
            samples.clear();
            samples.resize(moments as usize * CHANNELS, 0);
            let is_silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
            if !is_silent && !data.is_null() {
                let to = samples.as_mut_ptr().cast::<u8>();
                data.copy_to_nonoverlapping(to, samples.len() * SAMPLE_BYTES);
            }
            service.ReleaseBuffer(moments)?;
        }
        Ok(true)
    }
}

impl<'a> Playing<'a> {
    pub(super) fn open(outputs: &'a Outputs) -> Result<Self> {
        let playing = Self::prepare(outputs, 0)?;
        if let Err(error) = stay_loud_during_calls(&playing.client) {
            tracing::debug!(%error, "Windows may play this quieter during a call");
        }
        // Microsoft asks for something to play before the start, so that it begins without gaps.
        playing.play(&vec![0; playing.room()?])?;
        playing.start()?;
        Ok(playing)
    }

    /// How many samples Windows takes now.
    pub(super) fn room(&self) -> Result<usize> {
        // SAFETY: plain calls.
        let (size, waiting) = unsafe {
            (
                self.client.GetBufferSize()?,
                self.client.GetCurrentPadding()?,
            )
        };
        Ok(size.saturating_sub(waiting) as usize * CHANNELS)
    }

    /// Plays `samples`. An error if there is no room for all of them.
    pub(super) fn play(&self, samples: &[i16]) -> Result<()> {
        let (moments, _) = samples.as_chunks::<CHANNELS>();
        if moments.is_empty() {
            return Ok(());
        }
        let count = moments.len() as u32;
        // SAFETY: after `GetBuffer`, `room` is valid for so many moments until `ReleaseBuffer`. It is
        // written byte by byte, because nothing is said about its alignment.
        unsafe {
            let room = self.service.GetBuffer(count)?;
            room.copy_from_nonoverlapping(moments.as_ptr().cast(), size_of_val(moments));
            self.service.ReleaseBuffer(count, 0)
        }
    }
}

/// Windows plays other apps quieter during a call, but nobody expects that of another computer. The
/// stream itself is an ordinary one, not one for calls, so it makes no other app quieter.
fn stay_loud_during_calls(client: &IAudioClient) -> Result<()> {
    // SAFETY: plain calls that return objects of their own.
    unsafe {
        let session: IAudioSessionControl = client.GetService()?;
        let session: IAudioSessionControl2 = session.cast()?;
        session.SetDuckingPreference(true)
    }
}

/// This thread runs before ordinary ones, so that the sound has no gaps on a busy computer. Ends
/// when this is dropped.
pub(super) struct SoundPriority(HANDLE);

impl SoundPriority {
    /// `None` if Windows refuses. Then it goes on without.
    pub(super) fn start() -> Option<Self> {
        let mut group = 0;
        // SAFETY: the name is one that Windows knows, and `group` outlives the call.
        let started = unsafe { AvSetMmThreadCharacteristicsW(w!("Audio"), &raw mut group) };
        let refused = |error: &Error| tracing::debug!(%error, "no priority for sound");
        started.inspect_err(refused).ok().map(Self)
    }
}

impl Drop for SoundPriority {
    fn drop(&mut self) {
        // SAFETY: the handle comes from `start` on this thread and is not used afterwards.
        if let Err(error) = unsafe { AvRevertMmThreadCharacteristics(self.0) } {
            tracing::debug!(%error, "cannot give the priority back");
        }
    }
}
