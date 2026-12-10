use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_ACCESS_FLAGS, DESKTOP_CONTROL_FLAGS, GetUserObjectInformationW, HDESK,
    OpenInputDesktop, SetThreadDesktop, UOI_NAME,
};

const GENERIC_ALL: u32 = 0x1000_0000;
const DESKTOP_READOBJECTS: u32 = 0x0001;

/// True when the screen shows a desktop this process may not read, such as the
/// sign-in screen or a UAC prompt.
pub(crate) fn secure_desktop_active() -> bool {
    #[allow(unsafe_code)]
    // SAFETY: plain Win32 call; the handle is closed right away.
    let desktop = unsafe {
        OpenInputDesktop(
            DESKTOP_CONTROL_FLAGS(0),
            false,
            DESKTOP_ACCESS_FLAGS(DESKTOP_READOBJECTS),
        )
    };
    match desktop {
        Ok(handle) => {
            let name = desktop_name(handle);
            close(handle);
            name.as_deref() != Some("Default")
        }
        Err(_) => true,
    }
}

fn desktop_name(desktop: HDESK) -> Option<String> {
    let mut buffer = [0u16; 64];
    let mut needed = 0u32;
    #[allow(unsafe_code)]
    // SAFETY: the buffer outlives the call and its size in bytes is passed.
    let result = unsafe {
        GetUserObjectInformationW(
            HANDLE(desktop.0),
            UOI_NAME,
            Some(buffer.as_mut_ptr().cast()),
            (buffer.len() * 2) as u32,
            Some(&raw mut needed),
        )
    };
    result.ok()?;
    let length = buffer
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(buffer.get(..length)?))
}

fn close(desktop: HDESK) {
    #[allow(unsafe_code)]
    // SAFETY: the handle came from OpenInputDesktop and is not used afterwards.
    if let Err(error) = unsafe { CloseDesktop(desktop) } {
        tracing::debug!(%error, "CloseDesktop failed");
    }
}

thread_local! {
    static THREAD_FOLLOWER: std::cell::RefCell<DesktopFollower> =
        std::cell::RefCell::new(DesktopFollower::default());
}

/// Attaches the calling thread to the desktop that receives input right now. A thread
/// belongs to one desktop at a time, so every thread that captures or sends input calls this.
pub(crate) fn follow_input_desktop() -> Result<(), String> {
    THREAD_FOLLOWER.with(|follower| match follower.try_borrow_mut() {
        Ok(mut follower) => follower.follow(),
        Err(_) => Err("desktop follower is busy".to_owned()),
    })
}

/// Keeps the calling thread attached to whichever desktop currently receives input.
#[derive(Debug, Default)]
pub(crate) struct DesktopFollower {
    current: Option<(HDESK, String)>,
}

impl DesktopFollower {
    pub fn follow(&mut self) -> Result<(), String> {
        #[allow(unsafe_code)]
        // SAFETY: plain Win32 call returning an owned handle.
        let desktop = unsafe {
            OpenInputDesktop(
                DESKTOP_CONTROL_FLAGS(0),
                false,
                DESKTOP_ACCESS_FLAGS(GENERIC_ALL),
            )
        }
        .map_err(|error| format!("cannot open the input desktop: {error}"))?;
        let name = desktop_name(desktop).unwrap_or_default();
        if self
            .current
            .as_ref()
            .is_some_and(|(_, current)| *current == name)
        {
            close(desktop);
            return Ok(());
        }
        #[allow(unsafe_code)]
        // SAFETY: the agent thread owns no windows or hooks, so it may switch desktops.
        if let Err(error) = unsafe { SetThreadDesktop(desktop) } {
            close(desktop);
            return Err(format!("cannot switch to the input desktop: {error}"));
        }
        if let Some((previous, _)) = self.current.replace((desktop, name)) {
            close(previous);
        }
        Ok(())
    }
}
