//! Reads screen frames from a PipeWire node handed out by the ScreenCast portal.

use std::os::fd::OwnedFd;
use std::sync::{Arc, Mutex, mpsc as std_mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use cdrp_application::CancellationToken;
use cdrp_application::ports::{MediaError, RawFrame, ScreenCapture};
use cdrp_domain::MonitorInfo;
use pipewire as pw;
use pw::spa;
use pw::spa::buffer::ChunkFlags;
use pw::spa::buffer::meta::{MetaBitmap, MetaCursor};
use pw::spa::param::video::{VideoFormat, VideoInfoRaw};
use pw::spa::pod::{ChoiceValue, Pod, Value};

use super::live_screen::{LastShape, LiveScreen, PointerNews, ScreenView};
use super::pointer::PointerShape;
use super::portal::{PortalHub, PortalSession};

const START_TIMEOUT: Duration = Duration::from_secs(10);
/// Pointers are 24 to 96 pixels wide, or a few times that when someone set a large one.
const MAX_POINTER_SIZE: u32 = 1024;

/// A screen that is shared through the portal. Its viewers use one PipeWire stream together,
/// because the desktop tells each shape of the pointer only once.
pub(crate) struct SharedScreen {
    live: Arc<LiveScreen>,
    reading: Mutex<Reading>,
}

#[derive(Default)]
struct Reading {
    viewers: usize,
    stream: Option<PipeWireStream>,
}

impl std::fmt::Debug for SharedScreen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedScreen").finish_non_exhaustive()
    }
}

impl SharedScreen {
    pub fn new(pointer_shape: LastShape) -> Self {
        Self {
            live: Arc::new(LiveScreen::new(pointer_shape)),
            reading: Mutex::default(),
        }
    }
}

/// One viewer of a shared screen. The first one starts the stream, the last one ends it.
struct Viewing {
    monitor_id: u32,
    screen: Arc<SharedScreen>,
    view: ScreenView,
}

impl Viewing {
    fn start(
        session: &PortalSession,
        monitor_id: u32,
        pointer_shown: bool,
    ) -> Result<Self, MediaError> {
        let shared = session
            .streams
            .iter()
            .find(|stream| stream.info.id == monitor_id)
            .ok_or(MediaError::UnknownMonitor(monitor_id))?;
        let screen = Arc::clone(&shared.screen);
        let mut reading = screen
            .reading
            .lock()
            .map_err(|_| MediaError::Other("screen lock poisoned".to_owned()))?;
        if reading.stream.is_none() {
            screen.live.start_over();
            let live = Arc::clone(&screen.live);
            let connection = session.connect_pipewire()?;
            reading.stream = Some(PipeWireStream::start(connection, shared.node_id, live)?);
        }
        reading.viewers += 1;
        drop(reading);
        Ok(Self {
            monitor_id,
            view: ScreenView::new(Arc::clone(&screen.live), pointer_shown),
            screen,
        })
    }
}

impl Drop for Viewing {
    fn drop(&mut self) {
        if let Ok(mut reading) = self.screen.reading.lock() {
            reading.viewers -= 1;
            if reading.viewers == 0 {
                reading.stream = None;
            }
        }
    }
}

struct PipeWireStream {
    stop: pw::channel::Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl PipeWireStream {
    fn start(fd: OwnedFd, node_id: u32, screen: Arc<LiveScreen>) -> Result<Self, MediaError> {
        let (stop, stop_rx) = pw::channel::channel::<()>();
        let (ready_tx, ready_rx) = std_mpsc::channel::<Result<(), String>>();
        let thread = std::thread::Builder::new()
            .name("cdrp-pipewire".to_owned())
            .spawn(move || {
                if let Err(error) = run_stream(fd, node_id, screen, stop_rx, &ready_tx) {
                    let _ = ready_tx.send(Err(error.to_string()));
                }
            })
            .map_err(|error| MediaError::Other(error.to_string()))?;
        match ready_rx.recv_timeout(START_TIMEOUT) {
            Ok(Ok(())) => Ok(Self {
                stop,
                thread: Some(thread),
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
    screen: Arc<LiveScreen>,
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
            let pointer = buffer.find_meta::<MetaCursor>().and_then(pointer_news);
            let picture = buffer
                .datas_mut()
                .first_mut()
                .and_then(|data| picture(data, format));
            screen.update(pointer, picture);
        })
        .register()?;

    let format_pod = format_parameters()?;
    let pointer_pod = pointer_parameters()?;
    let mut params = [
        Pod::from_bytes(&format_pod).ok_or(pw::Error::CreationFailed)?,
        Pod::from_bytes(&pointer_pod).ok_or(pw::Error::CreationFailed)?,
    ];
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

/// The picture in a buffer. A buffer that only says that the pointer moved has none.
fn picture(data: &mut spa::buffer::Data, format: &VideoInfoRaw) -> Option<RawFrame> {
    if data.chunk().flags().contains(ChunkFlags::CORRUPTED) {
        return None;
    }
    let stride = usize::try_from(data.chunk().stride()).ok()?;
    let offset = data.chunk().offset() as usize;
    let size = data.chunk().size() as usize;
    to_bgra(data.data()?.get(offset..offset + size)?, stride, format)
}

/// `None` when the pointer is not on this screen.
fn pointer_news(cursor: &MetaCursor) -> Option<PointerNews> {
    if !cursor.is_valid() {
        return None;
    }
    let point = |point: spa::utils::Point| (point.x, point.y);
    Some(PointerNews {
        at: point(cursor.position()),
        shape: cursor
            .bitmap()
            .and_then(|bitmap| pointer_shape(bitmap, point(cursor.hotspot()))),
    })
}

fn pointer_shape(bitmap: &MetaBitmap, hotspot: (i32, i32)) -> Option<PointerShape> {
    let spa::utils::Rectangle { width, height } = bitmap.size();
    if width.max(height) > MAX_POINTER_SIZE {
        return None;
    }
    let bgra = if width == 0 || height == 0 {
        Vec::new()
    } else {
        let stride = usize::try_from(bitmap.stride()).ok()?;
        let size = (width as usize, height as usize);
        bgra_rows(bitmap.bitmap_data()?, stride, size, bitmap.format())?
    };
    Some(PointerShape {
        width: width as usize,
        height: height as usize,
        hotspot,
        bgra,
    })
}

/// Converts one buffer to tightly-strided BGRA.
fn to_bgra(bytes: &[u8], stride: usize, format: &VideoInfoRaw) -> Option<RawFrame> {
    let width = format.size().width;
    let height = format.size().height;
    let size = (width as usize, height as usize);
    if width == 0 || height == 0 {
        return None;
    }
    Some(RawFrame {
        width,
        height,
        stride: size.0 * 4,
        bgra: bgra_rows(bytes, stride, size, format.format())?,
    })
}

/// The pixels as BGRA, without gaps between the rows. `None` for a format that was not asked for
/// and for a buffer that is too small.
fn bgra_rows(
    bytes: &[u8],
    stride: usize,
    (width, height): (usize, usize),
    format: VideoFormat,
) -> Option<Vec<u8>> {
    let row_bytes = width * 4;
    let swap_red_blue = match format {
        VideoFormat::BGRx | VideoFormat::BGRA => false,
        VideoFormat::RGBx | VideoFormat::RGBA => true,
        _ => return None,
    };
    if stride < row_bytes {
        return None;
    }
    let mut bgra = Vec::with_capacity(row_bytes * height);
    for row in 0..height {
        let line = bytes.get(row * stride..row * stride + row_bytes)?;
        bgra.extend_from_slice(line);
    }
    if swap_red_blue {
        for pixel in bgra.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
    }
    Some(bgra)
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
    serialize(object)
}

/// Asks for the pointer's place and shape beside each picture. A desktop that draws the pointer
/// into the picture sends neither.
fn pointer_parameters() -> Result<Vec<u8>, pw::Error> {
    let bytes = |size: u32| {
        let pixels = size as usize * size as usize * 4;
        i32::try_from(size_of::<MetaCursor>() + size_of::<MetaBitmap>() + pixels)
            .map_err(|_| pw::Error::CreationFailed)
    };
    let sizes = spa::utils::ChoiceEnum::Range {
        default: bytes(64)?,
        min: bytes(1)?,
        max: bytes(MAX_POINTER_SIZE)?,
    };
    let property = |key, value| spa::pod::Property {
        key,
        flags: spa::pod::PropertyFlags::empty(),
        value,
    };
    serialize(spa::pod::Object {
        type_: spa::utils::SpaTypes::ObjectParamMeta.as_raw(),
        id: spa::param::ParamType::Meta.as_raw(),
        properties: vec![
            property(
                spa::sys::SPA_PARAM_META_type,
                Value::Id(spa::utils::Id(spa::sys::SPA_META_Cursor)),
            ),
            property(
                spa::sys::SPA_PARAM_META_size,
                Value::Choice(ChoiceValue::Int(spa::utils::Choice(
                    spa::utils::ChoiceFlags::empty(),
                    sizes,
                ))),
            ),
        ],
    })
}

fn serialize(object: spa::pod::Object) -> Result<Vec<u8>, pw::Error> {
    let (cursor, _) = spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &Value::Object(object),
    )
    .map_err(|_| pw::Error::CreationFailed)?;
    Ok(cursor.into_inner())
}

/// [`ScreenCapture`] backed by the Wayland ScreenCast portal.
pub(crate) struct PortalCapture {
    hub: Arc<PortalHub>,
    session: Arc<PortalSession>,
    viewing: Option<Viewing>,
    pointer_shown: bool,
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
            viewing: None,
            pointer_shown: true,
        })
    }

    /// Goes on in the portal session that took the place of this one, if there is one: someone
    /// has hidden the pointer.
    fn keep_up(&mut self) -> Result<(), MediaError> {
        let Some(newer) = self.hub.newer_than(&self.session) else {
            return Ok(());
        };
        if let Some(viewing) = &self.viewing {
            let next = Viewing::start(&newer, viewing.monitor_id, self.pointer_shown)?;
            self.viewing = Some(next);
        }
        self.session = newer;
        Ok(())
    }
}

impl ScreenCapture for PortalCapture {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        Ok(self.session.monitors().cloned().collect())
    }

    fn start(&mut self, monitor_id: u32) -> Result<(), MediaError> {
        self.viewing = None;
        self.viewing = Some(Viewing::start(
            &self.session,
            monitor_id,
            self.pointer_shown,
        )?);
        Ok(())
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<RawFrame>, MediaError> {
        self.keep_up()?;
        let viewing = self
            .viewing
            .as_mut()
            .ok_or_else(|| MediaError::Other("capture not started".to_owned()))?;
        Ok(viewing.view.next_frame(timeout))
    }

    fn stop(&mut self) {
        self.viewing = None;
    }

    fn can_hide_pointer(&self) -> bool {
        self.session.can_hide_pointer
    }

    fn show_pointer(&mut self, shown: bool) -> Result<(), MediaError> {
        if !shown {
            self.hub.take_pointer_out(&self.session)?;
            // At once, so that the new session ends when this viewer leaves.
            self.keep_up()?;
        }
        self.pointer_shown = shown;
        if let Some(viewing) = &mut self.viewing {
            viewing.view.pointer_shown = shown;
        }
        Ok(())
    }
}

impl Drop for PortalCapture {
    fn drop(&mut self) {
        self.viewing = None;
        self.hub.release(&self.session);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wishes_for_pictures_and_pointers_can_be_sent() {
        assert!(!format_parameters().unwrap().is_empty());
        assert!(!pointer_parameters().unwrap().is_empty());
    }

    #[test]
    fn pixels_become_bgra_without_gaps() {
        let two_rows = [1, 2, 3, 4, 9, 9, 5, 6, 7, 8, 9, 9];
        let rgba = bgra_rows(&two_rows, 6, (1, 2), VideoFormat::RGBA);
        assert_eq!(rgba, Some(vec![3, 2, 1, 4, 7, 6, 5, 8]));
        let bgra = bgra_rows(&two_rows, 6, (1, 2), VideoFormat::BGRA);
        assert_eq!(bgra, Some(vec![1, 2, 3, 4, 5, 6, 7, 8]));
        assert_eq!(bgra_rows(&two_rows, 6, (1, 3), VideoFormat::BGRA), None);
        assert_eq!(bgra_rows(&two_rows, 3, (1, 2), VideoFormat::BGRA), None);
        assert_eq!(bgra_rows(&two_rows, 6, (1, 2), VideoFormat::NV12), None);
    }
}
