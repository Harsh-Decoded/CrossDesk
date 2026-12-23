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
    start(web_command(&web_address(address)?))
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

/// "company.example/privacy" becomes a full address. Nothing but a web page is ever opened.
fn web_address(address: &str) -> io::Result<String> {
    let secure = address.strip_prefix("https://");
    let page = secure
        .or_else(|| address.strip_prefix("http://"))
        .unwrap_or(address);
    let is_plain = |c: char| c.is_ascii_graphic() && !matches!(c, '"' | '\'' | '<' | '>' | '\\');
    if page.contains("://") || !page.contains('.') || !page.chars().all(is_plain) {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let scheme = if address.starts_with("http://") {
        "http"
    } else {
        "https"
    };
    Ok(format!("{scheme}://{page}"))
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
        let address = |text| web_address(text).ok();
        assert_eq!(
            address("fennick.example/privacy").as_deref(),
            Some("https://fennick.example/privacy")
        );
        assert_eq!(
            address("http://intranet.example").as_deref(),
            Some("http://intranet.example")
        );
        for wrong in [
            "file:///etc/passwd",
            "calc",
            "a.example/\" & calc",
            "a.example b",
        ] {
            assert_eq!(address(wrong), None, "{wrong}");
        }
    }
}
