//! Asks the desktop (Explorer, GNOME, …) to open something in another program.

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
