//! Paths as file managers write them on the clipboard.

use std::ffi::OsString;
use std::fmt::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

/// Every program understands this format (RFC 2483).
pub(super) const URI_LIST: &str = "text/uri-list";
/// The desktop icons of Ubuntu understand nothing else, and copy files only like this.
pub(super) const GNOME_COPIED_FILES: &str = "x-special/gnome-copied-files";

/// The content of [`URI_LIST`].
pub(super) fn uri_list(paths: &[PathBuf]) -> String {
    let lines = paths.iter().map(|path| uri_of(path) + "\r\n");
    lines.collect()
}

/// The content of [`GNOME_COPIED_FILES`].
pub(super) fn gnome_copied_files(paths: &[PathBuf]) -> String {
    let lines = paths.iter().map(|path| format!("\n{}", uri_of(path)));
    "copy".to_owned() + &lines.collect::<String>()
}

fn uri_of(path: &Path) -> String {
    let mut uri = "file://".to_owned();
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            uri.push(char::from(*byte));
        } else {
            // Writing to a string cannot fail.
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri
}

/// The files in one of the two formats. The first line of the second one, "copy" or "cut", is no
/// address, and neither are the files of a network drive: they have no path.
pub(super) fn paths(content: &[u8]) -> Vec<PathBuf> {
    let lines = content.split(|byte| *byte == b'\n');
    let lines = lines.map(|line| line.strip_suffix(b"\r").unwrap_or(line));
    let paths = lines.filter_map(|line| line.strip_prefix(b"file://"));
    let paths = paths.filter(|path| path.starts_with(b"/"));
    paths
        .map(|path| OsString::from_vec(decoded(path)).into())
        .collect()
}

fn decoded(mut uri: &[u8]) -> Vec<u8> {
    let mut text = Vec::with_capacity(uri.len());
    while let Some((first, after_first)) = uri.split_first() {
        let (byte, rest) = number_at_start(uri).unwrap_or((*first, after_first));
        text.push(byte);
        uri = rest;
    }
    text
}

/// A special character as in "%20", and what comes after it.
fn number_at_start(uri: &[u8]) -> Option<(u8, &[u8])> {
    let [b'%', high, low, rest @ ..] = uri else {
        return None;
    };
    let digit = |byte: &u8| char::from(*byte).to_digit(16);
    let number = digit(high)? * 16 + digit(low)?;
    Some((u8::try_from(number).ok()?, rest))
}

/// Whether the content of [`URI_LIST`] names files, also on a network drive, on a phone or in the
/// trash. Browsers copy links in this format too.
pub(super) fn name_files(uri_list: &[u8]) -> bool {
    let list = String::from_utf8_lossy(uri_list);
    let addresses = list.lines().filter(|line| !line.starts_with('#'));
    let mut schemes = addresses.filter_map(|address| Some(address.split_once(':')?.0));
    schemes.any(|scheme| {
        let is = |name| scheme.eq_ignore_ascii_case(name);
        !is("http") && !is("https")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(paths: &[&str]) -> Vec<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn special_characters_are_written_as_numbers() {
        let path = Path::new("/run/1-2/Größe & Bericht #1 50%.txt");
        let expected = "file:///run/1-2/Gr%C3%B6%C3%9Fe%20%26%20Bericht%20%231%2050%25.txt";
        assert_eq!(uri_of(path), expected);
        assert_eq!(uri_of(Path::new("/a\nb\r")), "file:///a%0Ab%0D");
    }

    #[test]
    fn each_format_has_one_line_for_each_path() {
        let paths = paths(&["/a/one.txt", "/a/two"]);
        assert_eq!(uri_list(&paths), "file:///a/one.txt\r\nfile:///a/two\r\n");
        assert_eq!(
            gnome_copied_files(&paths),
            "copy\nfile:///a/one.txt\nfile:///a/two"
        );
    }

    #[test]
    fn paths_are_read_as_they_were_written() {
        let copied = paths(&["/home/ana/Größe & Bericht #1 50%.txt", "/a\nb\r", "/a/two"]);
        assert_eq!(super::paths(uri_list(&copied).as_bytes()), copied);
        assert_eq!(super::paths(gnome_copied_files(&copied).as_bytes()), copied);
        assert_eq!(super::paths(b"cut\nfile:///a/two"), paths(&["/a/two"]));
    }

    #[test]
    fn odd_addresses_do_no_harm() {
        let read = |address: &[u8]| super::paths(&[b"file://", address].concat());
        assert_eq!(read(b"/50%"), paths(&["/50%"]));
        assert_eq!(read(b"/%zz%2"), paths(&["/%zz%2"]));
        assert_eq!(read(b"/%+1"), paths(&["/%+1"]));
        let not_unicode = OsString::from_vec(b"/\xff.txt".to_vec());
        assert_eq!(read(b"/%FF.txt"), [PathBuf::from(not_unicode)]);
        assert!(read(b"").is_empty());
        assert!(read(b"other-computer/a.txt").is_empty());
    }

    #[test]
    fn only_links_to_web_pages_are_no_files() {
        for files in [
            "file:///a/one.txt\r\n",
            "smb://office/hr/contract.pdf",
            "trash:/0-contract.pdf",
            "https://example.com\r\nmtp://phone/DCIM/1.jpg\r\n",
        ] {
            assert!(name_files(files.as_bytes()), "{files}");
        }
        for no_files in [
            "",
            "https://example.com/a",
            "HTTP://example.com\r\n# note: a comment\r\nhttps://example.com\r\n",
        ] {
            assert!(!name_files(no_files.as_bytes()), "{no_files}");
        }
    }
}
