//! Reads screen frames from a PipeWire node handed out by the ScreenCast portal.

use std::os::fd::OwnedFd;
use std::sync::{Arc, mpsc as std_mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use cdrp_application::CancellationToken;
use cdrp_application::ports::{MediaError, RawFrame, ScreenCapture};
use cdrp_domain::MonitorInfo;
use pipewire as pw;
use pw::spa;
use pw::spa::param::video::{VideoFormat, VideoInfoRaw};
use pw::spa::pod::Pod;

use super::portal::{PortalHub, PortalSession};
use crate::latest_frame::LatestFrame;

const START_TIMEOUT: Duration = Duration::from_secs(10);

struct PipeWireStream {
    stop: pw::channel::Sender<()>,
    thread: Option<JoinHandle<()>>,
    frames: Arc<LatestFrame>,
}

impl PipeWireStream {
    fn start(fd: OwnedFd, node_id: u32) -> Result<Self, MediaError> {
        let frames = Arc::new(LatestFrame::default());
        let (stop, stop_rx) = pw::channel::channel::<()>();
        let (ready_tx, ready_rx) = std_mpsc::channel::<Result<(), String>>();
        let thread_frames = Arc::clone(&frames);
        let thread = std::thread::Builder::new()
            .name("cdrp-pipewire".to_owned())
            .spawn(move || {
                if let Err(error) = run_stream(fd, node_id, thread_frames, stop_rx, &ready_tx) {
                    let _ = ready_tx.send(Err(error.to_string()));
                }
            })
            .map_err(|error| MediaError::Other(error.to_string()))?;
        match ready_rx.recv_timeout(START_TIMEOUT) {
            Ok(Ok(())) => Ok(Self {
                stop,
                thread: Some(thread),
                frames,
            }),
            Ok(Err(error)) => Err(MediaError::CaptureUnavailable(error)),
            Err(_) => Err(MediaError::CaptureUnavailable(
                "PipeWire did not start".to_owned(),
            )),
        }
    }
}

impl Drop for PipeWireStream {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run_stream(
    fd: OwnedFd,
    node_id: u32,
    frames: Arc<LatestFrame>,
    stop: pw::channel::Receiver<()>,
    ready: &std_mpsc::Sender<Result<(), String>>,
) -> Result<(), pw::Error> {
    pw::init();
    let mainloop = pw::main_loop::MainLoopRc::new(None)?;
    let context = pw::context::ContextRc::new(&mainloop, None)?;
    let core = context.connect_fd_rc(fd, None)?;
    let stream = pw::stream::StreamBox::new(
        &core,
        "crossdesk-capture",
        pw::properties::properties! {
            *pw::keys::MEDIA_TYPE => "Video",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Screen",
        },
    )?;

    let _listener = stream
        .add_local_listener_with_user_data(VideoInfoRaw::default())
        .param_changed(|_, format, id, param| {
            let Some(param) = param else { return };
            if id == spa::param::ParamType::Format.as_raw() && format.parse(param).is_err() {
                tracing::warn!("unsupported PipeWire video format");
            }
        })
        .process(move |stream, format| {
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            let Some(data) = buffer.datas_mut().first_mut() else {
                return;
            };
            let stride = usize::try_from(data.chunk().stride()).unwrap_or(0);
            let offset = data.chunk().offset() as usize;
            let size = data.chunk().size() as usize;
            let Some(bytes) = data
                .data()
                .and_then(|bytes| bytes.get(offset..offset + size))
            else {
                return;
            };
            if let Some(frame) = to_bgra(bytes, stride, format) {
                frames.put(frame);
            }
        })
        .register()?;

    let format_pod = format_parameters()?;
    let mut params = [Pod::from_bytes(&format_pod).ok_or(pw::Error::CreationFailed)?];
    stream.connect(
        spa::utils::Direction::Input,
        Some(node_id),
        pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS,
        &mut params,
    )?;

    let quit_loop = mainloop.clone();
    let _stop = stop.attach(mainloop.loop_(), move |()| quit_loop.quit());
    let _ = ready.send(Ok(()));
    mainloop.run();
    Ok(())
}

/// Converts one buffer to tightly-strided BGRA.
fn to_bgra(bytes: &[u8], stride: usize, format: &VideoInfoRaw) -> Option<RawFrame> {
    let width = format.size().width;
    let height = format.size().height;
    let row_bytes = width as usize * 4;
    if width == 0 || height == 0 || stride < row_bytes {
        return None;
    }
    let swap_red_blue = match format.format() {
        VideoFormat::BGRx | VideoFormat::BGRA => false,
        VideoFormat::RGBx | VideoFormat::RGBA => true,
        _ => return None,
    };
    let mut bgra = Vec::with_capacity(row_bytes * height as usize);
    for row in 0..height as usize {
        let line = bytes.get(row * stride..row * stride + row_bytes)?;
        bgra.extend_from_slice(line);
    }
    if swap_red_blue {
        for pixel in bgra.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
    }
    Some(RawFrame {
        width,
        height,
        stride: row_bytes,
        bgra,
    })
}

fn format_parameters() -> Result<Vec<u8>, pw::Error> {
    let object = spa::pod::object!(
        spa::utils::SpaTypes::ObjectParamFormat,
        spa::param::ParamType::EnumFormat,
        spa::pod::property!(
            spa::param::format::FormatProperties::MediaType,
            Id,
            spa::param::format::MediaType::Video
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::MediaSubtype,
            Id,
            spa::param::format::MediaSubtype::Raw
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::VideoFormat,
            Choice,
            Enum,
            Id,
            VideoFormat::BGRx,
            VideoFormat::BGRx,
            VideoFormat::BGRA,
            VideoFormat::RGBx,
            VideoFormat::RGBA
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::VideoSize,
            Choice,
            Range,
            Rectangle,
            spa::utils::Rectangle {
                width: 1920,
                height: 1080
            },
            spa::utils::Rectangle {
                width: 1,
                height: 1
            },
            spa::utils::Rectangle {
                width: 8192,
                height: 8192
            }
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::VideoFramerate,
            Choice,
            Range,
            Fraction,
            spa::utils::Fraction { num: 30, denom: 1 },
            spa::utils::Fraction { num: 0, denom: 1 },
            spa::utils::Fraction { num: 144, denom: 1 }
        ),
    );
    let (cursor, _) = spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &spa::pod::Value::Object(object),
    )
    .map_err(|_| pw::Error::CreationFailed)?;
    Ok(cursor.into_inner())
}

/// [`ScreenCapture`] backed by the Wayland ScreenCast portal.
pub(crate) struct PortalCapture {
    hub: Arc<PortalHub>,
    session: Arc<PortalSession>,
    stream: Option<PipeWireStream>,
}

impl std::fmt::Debug for PortalCapture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PortalCapture").finish_non_exhaustive()
    }
}

impl PortalCapture {
    pub fn open(hub: Arc<PortalHub>, cancel: &CancellationToken) -> Result<Self, MediaError> {
        let session = hub.session(cancel)?;
        Ok(Self {
            hub,
            session,
            stream: None,
        })
    }
}

impl ScreenCapture for PortalCapture {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        Ok(self
            .session
            .streams
            .iter()
            .map(|s| s.info.clone())
            .collect())
    }

    fn start(&mut self, monitor_id: u32) -> Result<(), MediaError> {
        let stream = self
            .session
            .streams
            .iter()
            .find(|stream| stream.info.id == monitor_id)
            .ok_or(MediaError::UnknownMonitor(monitor_id))?;
        self.stream = None;
        self.stream = Some(PipeWireStream::start(
            self.session.pipewire_fd()?,
            stream.node_id,
        )?);
        Ok(())
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<RawFrame>, MediaError> {
        let stream = self
            .stream
            .as_ref()
            .ok_or_else(|| MediaError::Other("capture not started".to_owned()))?;
        Ok(stream.frames.take(timeout))
    }

    fn stop(&mut self) {
        self.stream = None;
    }
}

impl Drop for PortalCapture {
    fn drop(&mut self) {
        self.stream = None;
        self.hub.release(&self.session);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_pod_serializes() {
        assert!(!format_parameters().unwrap().is_empty());
    }
}
