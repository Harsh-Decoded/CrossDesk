//! Windows service that lets CrossDesk show and control the sign-in screen and UAC prompts.
//! Installed by the Windows installer; does nothing on other systems.

#[cfg(target_os = "windows")]
fn main() -> std::process::ExitCode {
    cdrp_platform::run_windows_service()
}

#[cfg(not(target_os = "windows"))]
fn main() -> std::process::ExitCode {
    eprintln!("The CrossDesk service only runs on Windows.");
    std::process::ExitCode::FAILURE
}
