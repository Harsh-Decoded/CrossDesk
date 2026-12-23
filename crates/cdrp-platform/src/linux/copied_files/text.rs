//! Text on the clipboard that only says where copied files are.

use std::env;
use std::time::Duration;

use cdrp_application::ports::SystemError;

use super::clipboard_reader::ClipboardReader;
use super::owner::{Change, ClipboardOwner};
use super::uris::{self, GNOME_COPIED_FILES, URI_LIST};
use crate::clipboard::{self, Found};

/// `arboard` waits as long for the text. So a slow program whose text arrives can also say in time
/// which formats it has.
const ANSWER_LIMIT: Duration = Duration::from_secs(4);

/// More than enough for a person who copies something in the meantime.
const LOOKS: usize = 3;

/// Finds out whether a text belongs to files. An error if nobody knows it now.
pub(crate) fn look_at_text(clipboard: &mut arboard::Clipboard) -> Result<Found, SystemError> {
    if !is_clipboard_of_x11() {
        return clipboard::look_at_text(clipboard);
    }
    let mut owner = ClipboardOwner::watch()?;
    for _ in 0..LOOKS {
        let found = look(clipboard)?;
        // Otherwise the text and the files can be from two different copies.
        if owner.change()? == Change::Nothing {
            return Ok(found);
        }
    }
    let message = "the clipboard changed each time it was read";
    Err(SystemError::Other(message.to_owned()))
}

fn look(clipboard: &mut arboard::Clipboard) -> Result<Found, SystemError> {
    match clipboard::read_text(clipboard)? {
        Some(text) => Ok(Found::new(text, has_files()?)),
        None => Ok(Found::Nothing),
    }
}

/// Whether what is copied in any program is on the clipboard of X11.
pub(super) fn is_clipboard_of_x11() -> bool {
    env::var_os("WAYLAND_DISPLAY").is_none()
        || env::var("XDG_CURRENT_DESKTOP").is_ok_and(|names| shares_clipboard_with_x11(&names))
}

/// Desktops that are built like GNOME do this on Wayland too. In others, such as KDE, a program
/// for X11 sees the clipboard only while it is in front.
fn shares_clipboard_with_x11(desktop_names: &str) -> bool {
    let is = |name: &str| desktop_names.split(':').any(|other| other == name);
    // Budgie calls itself GNOME too, but on Wayland it is built like others.
    !is("Budgie") && (is("GNOME") || is("Pantheon") || is("X-Cinnamon"))
}

/// Goes by the format and not by the paths: the files of a network drive have none.
fn has_files() -> Result<bool, SystemError> {
    let clipboard = ClipboardReader::new(ANSWER_LIMIT)?;
    let formats = clipboard.formats()?;
    if formats.contains(&clipboard.atom(GNOME_COPIED_FILES)?) {
        return Ok(true);
    }
    if !formats.contains(&clipboard.atom(URI_LIST)?) {
        return Ok(false);
    }
    let list = clipboard.read(URI_LIST)?.unwrap_or_default();
    Ok(uris::name_files(&list))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;
    use std::{mem, thread};

    use cdrp_application::ports::ClipboardPort;

    use super::super::other_program::{copy, copy_and, only_clipboard};
    use super::{GNOME_COPIED_FILES, URI_LIST, shares_clipboard_with_x11};
    use crate::clipboard::{self, DesktopClipboard, Found};

    const TEXT: &str = "UTF8_STRING";
    const PATH: &str = "/home/ana/contract.pdf";
    const ADDRESS: &str = "file:///home/ana/contract.pdf\r\n";

    /// Copies as the file manager of GNOME does.
    const COPIED_FILE: [(&str, &str); 3] = [
        (GNOME_COPIED_FILES, "copy\nfile:///home/ana/contract.pdf"),
        (URI_LIST, ADDRESS),
        (TEXT, PATH),
    ];

    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn copied_files_are_not_text() {
        let _alone = only_clipboard();
        let clipboard = DesktopClipboard::new().unwrap();

        copy(&[(TEXT, "a note")]);
        assert_eq!(clipboard.read_text().unwrap().as_deref(), Some("a note"));

        copy(&COPIED_FILE);
        assert_eq!(clipboard.read_text().unwrap(), None);

        // The file manager was closed, and GNOME keeps only the text of what it had copied.
        copy(&[]);
        assert_eq!(clipboard.read_text().unwrap(), None);
        copy(&[(TEXT, PATH)]);
        assert_eq!(clipboard.read_text().unwrap(), None);

        // After something else, somebody can have copied the path itself.
        for text in ["another note", PATH] {
            copy(&[(TEXT, text)]);
            assert_eq!(clipboard.read_text().unwrap().as_deref(), Some(text));
        }
    }

    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn copied_files_that_are_not_on_a_local_disk_are_not_text() {
        let _alone = only_clipboard();
        let clipboard = DesktopClipboard::new().unwrap();
        for address in [
            "smb://office/hr/contract.pdf",
            "sftp://ana@office/home/ana/contract.pdf",
            "mtp://phone/DCIM/1.jpg",
            "trash:///secret.txt",
        ] {
            copy(&[(URI_LIST, address), (TEXT, address)]);
            assert_eq!(clipboard.read_text().unwrap(), None, "{address}");
            copy(&[(TEXT, address)]);
            assert_eq!(clipboard.read_text().unwrap(), None, "only {address}");
        }
    }

    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn copied_files_that_are_offered_only_as_gnome_does_are_not_text() {
        let _alone = only_clipboard();
        let clipboard = DesktopClipboard::new().unwrap();
        copy(&[
            (GNOME_COPIED_FILES, "copy\nfile:///home/ana/contract.pdf"),
            (TEXT, PATH),
        ]);
        assert_eq!(clipboard.read_text().unwrap(), None);
    }

    /// Windows, and KDE on Wayland.
    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn copied_files_are_not_text_where_only_arboard_can_look() {
        let _alone = only_clipboard();
        let mut clipboard = arboard::Clipboard::new().unwrap();
        copy(&COPIED_FILE);
        let found = clipboard::look_at_text(&mut clipboard).unwrap();
        assert!(matches!(found, Found::TextOfFiles(text) if text == PATH));
        copy(&[(TEXT, PATH)]);
        let found = clipboard::look_at_text(&mut clipboard).unwrap();
        assert!(matches!(found, Found::Text(text) if text == PATH));

        // This one has no path.
        let address = "smb://office/hr/contract.pdf";
        copy(&[(URI_LIST, address), (TEXT, address)]);
        let found = clipboard::look_at_text(&mut clipboard).unwrap();
        assert!(matches!(found, Found::TextOfFiles(text) if text == address));
        // A browser copied this one.
        let link = "https://example.com/a";
        copy(&[(URI_LIST, link), (TEXT, link)]);
        let found = clipboard::look_at_text(&mut clipboard).unwrap();
        assert!(matches!(found, Found::Text(text) if text == link));
    }

    #[test]
    fn some_wayland_desktops_share_the_clipboard_of_x11() {
        for desktop in [
            "ubuntu:GNOME",
            "GNOME-Classic:GNOME",
            "Pantheon",
            "X-Cinnamon",
        ] {
            assert!(shares_clipboard_with_x11(desktop), "{desktop}");
        }
        for desktop in ["", "KDE", "sway", "labwc:wlroots", "Budgie:GNOME"] {
            assert!(!shares_clipboard_with_x11(desktop), "{desktop}");
        }
    }

    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn a_link_that_a_browser_copied_is_text() {
        let _alone = only_clipboard();
        let clipboard = DesktopClipboard::new().unwrap();
        for link in ["https://example.com/a", "http://example.com/b"] {
            copy(&[(URI_LIST, link), (TEXT, link)]);
            assert_eq!(clipboard.read_text().unwrap().as_deref(), Some(link));
        }
    }

    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn a_copy_while_the_text_is_read_does_not_let_the_path_of_a_file_out() {
        let _alone = only_clipboard();
        let clipboard = DesktopClipboard::new().unwrap();

        // Files are copied while a program is asked for its note.
        for asked_for in [TEXT, "TARGETS"] {
            copy_and(&[(TEXT, "a note")], move |format| {
                if format == asked_for {
                    copy(&COPIED_FILE);
                }
                true
            });
            assert_eq!(clipboard.read_text().unwrap(), None, "{asked_for}");
            copy(&[(TEXT, PATH)]);
            assert_eq!(clipboard.read_text().unwrap(), None, "only {asked_for}");
        }

        // The path was read, and the files are gone already.
        copy_and(&COPIED_FILE, |format| {
            if format == TEXT {
                copy(&[(TEXT, "a note")]);
            }
            true
        });
        assert_eq!(clipboard.read_text().unwrap().as_deref(), Some("a note"));
    }

    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn a_clipboard_that_never_stays_the_same_is_an_error() {
        fn copy_again_and_again() {
            copy_and(&[(TEXT, "a note")], |format| {
                if format == TEXT {
                    copy_again_and_again();
                }
                true
            });
        }
        let _alone = only_clipboard();
        copy_again_and_again();
        assert!(DesktopClipboard::new().unwrap().read_text().is_err());
        copy(&[]);
    }

    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn files_that_a_file_manager_names_late_are_not_text() {
        let _alone = only_clipboard();
        let clipboard = DesktopClipboard::new().unwrap();
        let mut is_late = true;
        copy_and(&COPIED_FILE, move |format| {
            // GNOME passes each question on by itself, so the text can be there first.
            format == TEXT || !mem::take(&mut is_late)
        });
        assert!(clipboard.read_text().is_err());
        assert_eq!(clipboard.read_text().unwrap(), None);
    }

    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn the_text_of_a_slow_program_is_read() {
        let _alone = only_clipboard();
        let clipboard = DesktopClipboard::new().unwrap();
        copy_and(&[(TEXT, "a note")], |_| {
            thread::sleep(Duration::from_millis(2500));
            true
        });
        assert_eq!(clipboard.read_text().unwrap().as_deref(), Some("a note"));
    }
}
