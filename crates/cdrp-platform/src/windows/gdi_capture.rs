use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HGDIOBJ, ReleaseDC, SRCCOPY, SelectObject,
};

use std::time::Duration;

use cdrp_application::ports::{MediaError, RawFrame, ScreenCapture};
use cdrp_domain::MonitorInfo;

use crate::agent_protocol::ScreenRect;
use crate::windows::capture::list_monitors;

/// Copies one area of the current thread's desktop as tightly packed BGRA.
/// GDI is slower than Windows Graphics Capture but also works on the secure desktop.
pub(crate) fn capture(screen: ScreenRect) -> Result<Vec<u8>, String> {
    let width = i32::try_from(screen.width).map_err(|_| "screen too wide".to_owned())?;
    let height = i32::try_from(screen.height).map_err(|_| "screen too tall".to_owned())?;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // Negative height means rows run top to bottom.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let byte_count = screen.width as usize * screen.height as usize * 4;

    #[allow(unsafe_code)]
    // SAFETY: every GDI object created here is released before returning, and the DIB
    // section's memory is only read while the bitmap is alive.
    unsafe {
        let screen_dc = GetDC(None);
        let memory_dc = CreateCompatibleDC(Some(screen_dc));
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            Some(memory_dc),
            &raw const info,
            DIB_RGB_COLORS,
            &raw mut bits,
            None,
            0,
        );
        let result = match bitmap {
            Ok(bitmap) => {
                let previous = SelectObject(memory_dc, HGDIOBJ(bitmap.0));
                let copied = BitBlt(
                    memory_dc,
                    0,
                    0,
                    width,
                    height,
                    Some(screen_dc),
                    screen.x,
                    screen.y,
                    SRCCOPY | CAPTUREBLT,
                );
                let pixels = match copied {
                    Ok(()) if !bits.is_null() => {
                        Ok(std::slice::from_raw_parts(bits.cast::<u8>(), byte_count).to_vec())
                    }
                    Ok(()) => Err("no bitmap memory".to_owned()),
                    Err(error) => Err(format!("BitBlt failed: {error}")),
                };
                SelectObject(memory_dc, previous);
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
                pixels
            }
            Err(error) => Err(format!("CreateDIBSection failed: {error}")),
        };
        let _ = DeleteDC(memory_dc);
        ReleaseDC(None, screen_dc);
        result
    }
}

/// Screen capture with plain GDI copies. Slower than Windows Graphics Capture, but it
/// works on every Windows version, so it is the fallback when that API fails.
#[derive(Debug, Default)]
pub(crate) struct GdiScreenCapture {
    screen: Option<ScreenRect>,
    last: Option<Vec<u8>>,
}

impl ScreenCapture for GdiScreenCapture {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        Ok(list_monitors()?.into_iter().map(|(info, _)| info).collect())
    }

    fn start(&mut self, monitor_id: u32) -> Result<(), MediaError> {
        let monitor = self
            .monitors()?
            .into_iter()
            .find(|monitor| monitor.id == monitor_id)
            .ok_or(MediaError::UnknownMonitor(monitor_id))?;
        self.screen = Some(ScreenRect::from(&monitor));
        self.last = None;
        Ok(())
    }

    /// Returns `None` when nothing changed since the last picture.
    fn next_frame(&mut self, _timeout: Duration) -> Result<Option<RawFrame>, MediaError> {
        let screen = self
            .screen
            .ok_or_else(|| MediaError::Other("capture not started".to_owned()))?;
        let bgra = capture(screen).map_err(MediaError::CaptureUnavailable)?;
        if self.last.as_ref() == Some(&bgra) {
            return Ok(None);
        }
        self.last = Some(bgra.clone());
        Ok(Some(RawFrame {
            width: screen.width,
            height: screen.height,
            stride: screen.width as usize * 4,
            bgra,
        }))
    }

    fn stop(&mut self) {
        self.screen = None;
        self.last = None;
    }
}
