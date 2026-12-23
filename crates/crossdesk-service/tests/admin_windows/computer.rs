//! The computer that the visitor controls: its screen, the service, Task Manager, and normal
//! programs. Everything is put back when a test is over.

use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_DEVICE_INFO_TYPE, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_PATH_INFO, DisplayConfigGetDeviceInfo, DisplayConfigSetDeviceInfo,
    GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};
use windows::Win32::Foundation::{HANDLE, HWND, POINT, RECT, WAIT_OBJECT_0};
use windows::Win32::Graphics::Gdi::{
    CDS_TYPE, ChangeDisplaySettingsW, DEVMODEW, DISP_CHANGE_SUCCESSFUL, DM_PELSHEIGHT,
    DM_PELSWIDTH, MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint,
};
use windows::Win32::Security::Authorization::ConvertStringSidToSidW;
use windows::Win32::Security::{
    CreateRestrictedToken, GetLengthSid, LUA_TOKEN, PSID, SID_AND_ATTRIBUTES, SetTokenInformation,
    TOKEN_ALL_ACCESS, TOKEN_MANDATORY_LABEL, TokenIntegrityLevel,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateProcessAsUserW, GetCurrentProcess, OpenProcessToken,
    PROCESS_INFORMATION, STARTUPINFOW, WaitForSingleObject,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, SendInput};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, FindWindowW, GA_ROOT, GetAncestor, GetWindowRect, HWND_TOP,
    SWP_SHOWWINDOW, SetWindowPos, WindowFromPoint,
};
use windows::core::{PCWSTR, PWSTR, w};

const SERVICE: &str = "CrossDeskService";
const WAIT: Duration = Duration::from_secs(20);
const APP_WAIT_MS: u32 = 120_000;

pub fn wait_until(mut done: impl FnMut() -> bool, otherwise: &str) -> Result<(), String> {
    let start = Instant::now();
    while !done() {
        if start.elapsed() > WAIT {
            return Err(otherwise.to_owned());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// Like the CrossDesk app. Other programs are told smaller numbers on a scaled screen.
pub fn see_real_pixels() {
    // Fails only when it was done before.
    // SAFETY: no preconditions.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// A screen that is scaled to 150 %, as on many laptops.
pub struct ScaledScreen {
    before: ScreenScale,
}

/// Steps above or below the size that Windows recommends. Windows has no documented way to set
/// it. This is what its own Settings app does.
#[repr(C)]
#[derive(Clone, Copy)]
struct ScreenScale {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    steps: i32,
}

#[repr(C)]
struct ScreenScales {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    lowest: i32,
    now: i32,
    highest: i32,
}

const READ_SCALES: DISPLAYCONFIG_DEVICE_INFO_TYPE = DISPLAYCONFIG_DEVICE_INFO_TYPE(-3);
const SET_SCALE: DISPLAYCONFIG_DEVICE_INFO_TYPE = DISPLAYCONFIG_DEVICE_INFO_TYPE(-4);

impl ScaledScreen {
    pub fn new() -> Self {
        see_real_pixels();
        use_full_hd();
        let scales = read_scales();
        let scale = |steps| ScreenScale {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: SET_SCALE,
                size: size_of::<ScreenScale>() as u32,
                ..scales.header
            },
            steps,
        };
        let screen = Self {
            before: scale(scales.now),
        };
        set_scale(scale(scales.highest.min(scales.now + 2)));
        wait_until(|| dots_per_inch() > 96, "the screen is not scaled").unwrap();
        screen
    }
}

impl Drop for ScaledScreen {
    fn drop(&mut self) {
        set_scale(self.before);
        // SAFETY: no mode means the one that is saved for this computer.
        unsafe { ChangeDisplaySettingsW(None, CDS_TYPE(0)) };
    }
}

/// Windows does not offer 150 % on a small screen.
fn use_full_hd() {
    let mode = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        dmPelsWidth: 1920,
        dmPelsHeight: 1080,
        dmFields: DM_PELSWIDTH | DM_PELSHEIGHT,
        ..Default::default()
    };
    // SAFETY: the mode outlives the call.
    let changed = unsafe { ChangeDisplaySettingsW(Some(&raw const mode), CDS_TYPE(0)) };
    assert_eq!(changed, DISP_CHANGE_SUCCESSFUL);
}

fn read_scales() -> ScreenScales {
    // SAFETY: the buffers have the sizes that Windows asked for and outlive the calls.
    unsafe {
        let (mut paths, mut modes) = (0, 0);
        let _ = GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &raw mut paths, &raw mut modes);
        let mut path = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        let _ = QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &raw mut paths,
            path.as_mut_ptr(),
            &raw mut modes,
            mode.as_mut_ptr(),
            None,
        );
        let screen = path.first().unwrap().sourceInfo;
        let mut scales = ScreenScales {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: READ_SCALES,
                size: size_of::<ScreenScales>() as u32,
                adapterId: screen.adapterId,
                id: screen.id,
            },
            lowest: 0,
            now: 0,
            highest: 0,
        };
        assert_eq!(DisplayConfigGetDeviceInfo((&raw mut scales).cast()), 0);
        scales
    }
}

fn set_scale(mut scale: ScreenScale) {
    // SAFETY: the header names the real size of the structure.
    unsafe { DisplayConfigSetDeviceInfo((&raw mut scale).cast()) };
}

fn dots_per_inch() -> u32 {
    let (mut x, mut y) = (0, 0);
    // SAFETY: the numbers outlive the call.
    unsafe {
        let screen = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &raw mut x, &raw mut y).unwrap();
    }
    x
}

/// The CrossDesk service, installed as the installer does it.
pub struct InstalledService;

impl InstalledService {
    pub fn start(program: &Path) -> Self {
        let program = format!("\"{}\"", program.display());
        assert!(
            service_control(&["create", SERVICE, "binPath=", &program]),
            "not an administrator, or CrossDesk is installed on this computer"
        );
        let service = Self;
        assert!(service_control(&["start", SERVICE]));
        wait_until(agent_is_running, "the service did not start its agent").unwrap();
        service
    }
}

impl Drop for InstalledService {
    fn drop(&mut self) {
        service_control(&["stop", SERVICE]);
        service_control(&["delete", SERVICE]);
    }
}

fn service_control(arguments: &[&str]) -> bool {
    let done = Command::new("sc.exe").args(arguments).status();
    done.unwrap().success()
}

fn agent_is_running() -> bool {
    let mut pipes = std::fs::read_dir(r"\\.\pipe\").unwrap().flatten();
    pipes.any(|pipe| {
        pipe.file_name()
            .to_string_lossy()
            .starts_with("crossdesk-agent-")
    })
}

pub struct TaskManager(Child);

impl TaskManager {
    /// Opens it in the corner of the screen, away from the window of the app.
    pub fn open() -> Self {
        let program = Self(Command::new("taskmgr.exe").spawn().unwrap());
        // It goes back to its own place while it starts, so move it until it stays.
        wait_until(move_task_manager, "Task Manager did not open").unwrap();
        program
    }
}

fn move_task_manager() -> bool {
    let Some(window) = task_manager() else {
        return false;
    };
    // SAFETY: plain Win32 calls.
    unsafe {
        let _ = SetWindowPos(window, Some(HWND_TOP), 0, 0, 900, 600, SWP_SHOWWINDOW);
        std::thread::sleep(Duration::from_secs(1));
        GetAncestor(WindowFromPoint(place_to_click(window)), GA_ROOT) == window
    }
}

/// Near the top, because another window can cover the rest of Task Manager. Left of the middle,
/// because its search box is there.
pub fn place_to_click(window: HWND) -> POINT {
    let mut place = RECT::default();
    // SAFETY: the rectangle outlives the call.
    unsafe { GetWindowRect(window, &raw mut place) }.unwrap();
    POINT {
        x: place.left + (place.right - place.left) / 4,
        y: place.top + 15,
    }
}

impl Drop for TaskManager {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

pub fn task_manager() -> Option<HWND> {
    // SAFETY: both texts are constants.
    unsafe { FindWindowW(w!("TaskManagerWindow"), PCWSTR::null()) }.ok()
}

/// Runs a command line without the rights of an administrator, and waits for it.
pub fn run_as_normal_program(command: &str) {
    let mut command: Vec<u16> = command.encode_utf16().chain([0]).collect();
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    // SAFETY: everything that is passed outlives the calls.
    unsafe {
        // Windows lets only the program with the last input choose the window in front.
        SendInput(&[INPUT::default()], size_of::<INPUT>() as i32);
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        CreateProcessAsUserW(
            Some(normal_token()),
            PCWSTR::null(),
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_NO_WINDOW,
            None,
            PCWSTR::null(),
            &raw const startup,
            &raw mut process,
        )
        .unwrap();
        assert_eq!(
            WaitForSingleObject(process.hProcess, APP_WAIT_MS),
            WAIT_OBJECT_0
        );
    }
}

/// Windows gives the programs of an administrator such a token, until UAC was answered.
fn normal_token() -> HANDLE {
    const SE_GROUP_INTEGRITY: u32 = 0x20;
    // SAFETY: everything that is passed outlives the calls. This program ends soon, so it leaves
    // the handles and the SID to Windows.
    unsafe {
        let mut own = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &raw mut own).unwrap();
        let mut token = HANDLE::default();
        CreateRestrictedToken(own, LUA_TOKEN, None, None, None, &raw mut token).unwrap();
        let mut medium = PSID::default();
        ConvertStringSidToSidW(w!("S-1-16-8192"), &raw mut medium).unwrap();
        let label = TOKEN_MANDATORY_LABEL {
            Label: SID_AND_ATTRIBUTES {
                Sid: medium,
                Attributes: SE_GROUP_INTEGRITY,
            },
        };
        let size = size_of_val(&label) as u32 + GetLengthSid(medium);
        SetTokenInformation(token, TokenIntegrityLevel, (&raw const label).cast(), size).unwrap();
        token
    }
}
