//! The desktop around the app (Explorer, GNOME, …): opening something in another program, and how
//! the bar with the tray icons looks.

use std::io;
use std::path::Path;
use std::process::Command;

/// Shows a file in the file manager.
pub fn show_in_folder(file: &Path) -> io::Result<()> {
    start(show_command(file)?)
}

/// Opens a web page in the browser.
pub fn open_web_page(address: &str) -> io::Result<()> {
    if !is_web_page(address) {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    start(web_command(address))
}

#[cfg(target_os = "windows")]
fn show_command(file: &Path) -> io::Result<Command> {
    use std::os::windows::process::CommandExt;

    let mut command = Command::new("explorer.exe");
    // Explorer has its own rules for quotes. A file name on Windows never has one in it.
    command.raw_arg(format!("/select,\"{}\"", file.display()));
    Ok(command)
}

#[cfg(target_os = "windows")]
fn web_command(address: &str) -> Command {
    let mut command = Command::new("explorer.exe");
    command.arg(address);
    command
}

/// There is no common way to select the file, so the folder must do.
#[cfg(not(target_os = "windows"))]
fn show_command(file: &Path) -> io::Result<Command> {
    let folder = file
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    let mut command = Command::new("xdg-open");
    command.arg(folder);
    Ok(command)
}

#[cfg(not(target_os = "windows"))]
fn web_command(address: &str) -> Command {
    let mut command = Command::new("xdg-open");
    command.arg(address);
    command
}

/// The programs behind [`web_command`] open files and other programs as well.
fn is_web_page(address: &str) -> bool {
    address.starts_with("https://") || address.starts_with("http://")
}

fn start(mut command: Command) -> io::Result<()> {
    let mut program = command.spawn()?;
    // Without waiting for it, the program would stay in the process list after it ended.
    std::thread::spawn(move || program.wait());
    Ok(())
}

/// The bar that the tray icons stand on. An icon in one colour must stand out from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taskbar {
    Light,
    Dark,
    Unknown,
}

/// Can change at any time, so ask again now and then.
#[cfg(target_os = "windows")]
pub fn taskbar() -> Taskbar {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;

    let mut is_light: u32 = 0;
    let mut bytes = u32::BITS / 8;
    // SAFETY: both pointers are valid for the whole call, and `bytes` is the size of `is_light`.
    #[allow(unsafe_code)]
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut is_light).cast()),
            Some(&raw mut bytes),
        )
    };
    match (read.is_ok(), is_light) {
        (false, _) => Taskbar::Unknown,
        (true, 0) => Taskbar::Dark,
        (true, _) => Taskbar::Light,
    }
}

/// The top bar of GNOME is always dark. Other desktops do not say.
#[cfg(not(target_os = "windows"))]
pub fn taskbar() -> Taskbar {
    let is_gnome = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|name| name.contains("GNOME"));
    if is_gnome {
        Taskbar::Dark
    } else {
        Taskbar::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_pages_are_opened() {
        assert!(is_web_page("https://fennick.example/privacy"));
        assert!(is_web_page("http://intranet.example"));
        for wrong in ["file:///etc/passwd", "calc", "fennick.example"] {
            let refused = open_web_page(wrong).unwrap_err();
            assert_eq!(refused.kind(), io::ErrorKind::InvalidInput, "{wrong}");
        }
    }
}
