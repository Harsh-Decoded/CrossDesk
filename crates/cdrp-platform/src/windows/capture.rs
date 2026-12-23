//! Screen capture with Windows Graphics Capture (Windows 10 1903+).

use std::sync::Arc;
use std::time::Duration;

use cdrp_application::ports::{MediaError, RawFrame, ScreenCapture};
use cdrp_domain::MonitorInfo;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use windows_capture::capture::{CaptureControl, Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::{GraphicsCaptureApi, InternalCaptureControl};
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};

use crate::latest_frame::LatestFrame;

const MONITORINFOF_PRIMARY: u32 = 1;

type HandlerError = Box<dyn std::error::Error + Send + Sync>;

fn media_error(error: impl std::fmt::Display) -> MediaError {
    MediaError::CaptureUnavailable(error.to_string())
}

struct FrameHandler {
    frames: Arc<LatestFrame>,
}

impl GraphicsCaptureApiHandler for FrameHandler {
    type Flags = Arc<LatestFrame>;
    type Error = HandlerError;

    fn new(context: Context<Self::Flags>) -> Result<Self, Self::Error> {
        Ok(Self {
            frames: context.flags,
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame<'_>,
        _control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        let buffer = frame.buffer()?;
        let width = buffer.width();
        let height = buffer.height();
        let mut packed = Vec::new();
        let bgra = buffer.as_nopadding_buffer(&mut packed).to_vec();
        self.frames.put(RawFrame {
            width,
            height,
            stride: width as usize * 4,
            bgra,
        });
        Ok(())
    }
}

fn monitor_rect(monitor: &Monitor) -> (i32, i32, bool) {
    let mut info = MONITORINFO {
        cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).unwrap_or(0),
        ..Default::default()
    };
    // SAFETY: the handle comes from a live `Monitor` and `info` is a correctly sized MONITORINFO.
    #[allow(unsafe_code)]
    let ok = unsafe { GetMonitorInfoW(HMONITOR(monitor.as_raw_hmonitor()), &raw mut info) };
    if ok.as_bool() {
        (
            info.rcMonitor.left,
            info.rcMonitor.top,
            info.dwFlags & MONITORINFOF_PRIMARY != 0,
        )
    } else {
        (0, 0, false)
    }
}

pub(crate) fn list_monitors() -> Result<Vec<(MonitorInfo, Monitor)>, MediaError> {
    let monitors = Monitor::enumerate().map_err(media_error)?;
    Ok(monitors
        .into_iter()
        .enumerate()
        .map(|(index, monitor)| {
            let (x, y, primary) = monitor_rect(&monitor);
            let info = MonitorInfo {
                id: u32::try_from(index).unwrap_or(u32::MAX),
                name: monitor
                    .name()
                    .unwrap_or_else(|_| format!("Display {}", index + 1)),
                x,
                y,
                width: monitor.width().unwrap_or(0),
                height: monitor.height().unwrap_or(0),
                primary,
            };
            (info, monitor)
        })
        .collect())
}

/// Before version 2004, Windows 10 always draws the pointer.
fn can_choose_pointer() -> bool {
    GraphicsCaptureApi::is_cursor_settings_supported().unwrap_or(false)
}

/// Optional capture features, only where this Windows has them: asking for a missing one
/// makes the whole capture fail. Windows 10 cannot hide the yellow capture border, for example.
fn supported_options(pointer_shown: bool) -> (CursorCaptureSettings, DrawBorderSettings) {
    let cursor = if !can_choose_pointer() {
        CursorCaptureSettings::Default
    } else if pointer_shown {
        CursorCaptureSettings::WithCursor
    } else {
        CursorCaptureSettings::WithoutCursor
    };
    let border = if GraphicsCaptureApi::is_border_settings_supported().unwrap_or(false) {
        DrawBorderSettings::WithoutBorder
    } else {
        DrawBorderSettings::Default
    };
    (cursor, border)
}

pub(crate) struct WindowsCapture {
    frames: Arc<LatestFrame>,
    control: Option<CaptureControl<FrameHandler, HandlerError>>,
    monitor: Option<Monitor>,
    pointer_shown: bool,
}

impl std::fmt::Debug for WindowsCapture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowsCapture").finish_non_exhaustive()
    }
}

impl WindowsCapture {
    pub fn new() -> Self {
        Self {
            frames: Arc::new(LatestFrame::default()),
            control: None,
            monitor: None,
            pointer_shown: true,
        }
    }

    /// Starts a capture. The one that is running ends only when the new one works.
    fn capture(&mut self, monitor: Monitor) -> Result<(), MediaError> {
        let (cursor, border) = supported_options(self.pointer_shown);
        // Not the old place, because an old picture must not come after the new choice.
        let frames = Arc::new(LatestFrame::default());
        let settings = Settings::new(
            monitor,
            cursor,
            border,
            SecondaryWindowSettings::Default,
            MinimumUpdateIntervalSettings::Default,
            DirtyRegionSettings::Default,
            ColorFormat::Bgra8,
            Arc::clone(&frames),
        );
        let control = FrameHandler::start_free_threaded(settings).map_err(media_error)?;
        self.stop();
        self.frames = frames;
        self.control = Some(control);
        self.monitor = Some(monitor);
        Ok(())
    }
}

impl ScreenCapture for WindowsCapture {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        Ok(list_monitors()?.into_iter().map(|(info, _)| info).collect())
    }

    fn start(&mut self, monitor_id: u32) -> Result<(), MediaError> {
        let monitor = list_monitors()?
            .into_iter()
            .find(|(info, _)| info.id == monitor_id)
            .map(|(_, monitor)| monitor)
            .ok_or(MediaError::UnknownMonitor(monitor_id))?;
        self.capture(monitor)
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<RawFrame>, MediaError> {
        if self.control.is_none() {
            return Err(MediaError::Other("capture not started".to_owned()));
        }
        Ok(self.frames.take(timeout))
    }

    fn stop(&mut self) {
        if let Some(control) = self.control.take()
            && let Err(error) = control.stop()
        {
            tracing::debug!(?error, "capture stop failed");
        }
    }

    fn can_hide_pointer(&self) -> bool {
        can_choose_pointer()
    }

    /// Windows takes this choice only at the start of a capture.
    fn show_pointer(&mut self, shown: bool) -> Result<(), MediaError> {
        self.pointer_shown = shown;
        match self.monitor {
            Some(monitor) if self.control.is_some() => self.capture(monitor),
            _ => Ok(()),
        }
    }
}

impl Drop for WindowsCapture {
    fn drop(&mut self) {
        self.stop();
    }
}
