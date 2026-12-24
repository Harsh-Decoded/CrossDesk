//! `crossdesk-service.exe`, installed by the Windows installer. One program, three jobs:
//!
//! - no argument: the `CrossDeskService` Windows service (LocalSystem);
//! - `--agent`: shows the lock screen and UAC prompts to the app, and does its input (ADR-011,
//!   ADR-016);
//! - `--sign-in-host`: accepts viewers while nobody is signed in (ADR-013).
//!
//! It does nothing on other systems.

#[cfg(target_os = "windows")]
mod logging;
#[cfg(any(target_os = "windows", test))]
mod policy;
#[cfg(target_os = "windows")]
mod sign_in_host;
// Only Windows uses all of it; other systems build it for the tests.
#[cfg(any(target_os = "windows", test))]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod store;

#[cfg(target_os = "windows")]
fn main() -> std::process::ExitCode {
    use std::sync::Arc;

    let Some(store) = store::MachineStore::for_this_machine() else {
        eprintln!("Cannot find the service's data folder.");
        return std::process::ExitCode::FAILURE;
    };
    logging::start(store.folder());
    cdrp_platform::see_real_pixels();
    if std::env::args().any(|argument| argument == cdrp_platform::SIGN_IN_HOST_ARGUMENT) {
        return sign_in_host::run(&store);
    }
    cdrp_platform::run_windows_service(Arc::new(store))
}

#[cfg(not(target_os = "windows"))]
fn main() -> std::process::ExitCode {
    eprintln!("The CrossDesk service only runs on Windows.");
    std::process::ExitCode::FAILURE
}
