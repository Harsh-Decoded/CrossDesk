//! A file manager that runs beside the test, as small as it can be.
//!
//! It is this test program again, with one test that never runs alone. How it went comes back as
//! the exit code.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{ERROR_INVALID_DATA, FILETIME, HGLOBAL, S_FALSE, S_OK};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;
use windows::Win32::System::Com::{
    DVASPECT_CONTENT, FORMATETC, IDataObject, IStream, STATFLAG_NONAME, STATSTG, TYMED,
    TYMED_HGLOBAL, TYMED_ISTREAM,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EnumClipboardFormats, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{OleGetClipboard, OleInitialize, ReleaseStgMedium};
use windows::Win32::UI::Shell::{
    CFSTR_FILECONTENTS, CFSTR_FILEDESCRIPTORW, FD_WRITESTIME, FILEDESCRIPTORW,
};
use windows::core::{HRESULT, PCWSTR, Result};

use crate::{file_manager, window};

const JOB: &str = "CROSSDESK_TEST_JOB";
const PATHS: &str = "CROSSDESK_TEST_PATHS";

const LONGEST_JOB: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// Takes from the clipboard what tools do that want everything on it. Nothing of that may read
    /// a file.
    Look,
    /// Ctrl+V in the folder that is named.
    PasteInto,
    /// Ctrl+C with files of this computer, without OLE.
    Copy,
    /// Takes the steps of a `FileManager`.
    ManageFiles,
    /// Reads everything on the clipboard, as the clipboard history of Windows does.
    ReadEverything,
}

pub struct Running(mpsc::Receiver<HRESULT>);

impl Running {
    pub fn result(self) -> HRESULT {
        self.0.recv_timeout(LONGEST_JOB).unwrap()
    }
}

pub fn program(job: Job, paths: &[&Path]) -> Command {
    let mut program = Command::new(std::env::current_exe().unwrap());
    program
        .args(["another_program::does_its_job", "--exact", "--ignored"])
        .env(JOB, format!("{job:?}"))
        .env(PATHS, std::env::join_paths(paths).unwrap());
    program
}

pub fn start(job: Job, paths: &[&Path]) -> Running {
    let mut program = program(job, paths).stdout(Stdio::null()).spawn().unwrap();
    let (done, result) = mpsc::channel();
    thread::spawn(move || {
        let code = program.wait().unwrap().code().unwrap();
        // The test may have failed already.
        let _ = done.send(HRESULT(code));
    });
    Running(result)
}

#[test]
#[ignore = "started by the other tests"]
fn does_its_job() {
    let Ok(job) = std::env::var(JOB) else {
        return;
    };
    let paths = std::env::var_os(PATHS).unwrap();
    let paths: Vec<PathBuf> = std::env::split_paths(&paths).collect();
    let result = match job.as_str() {
        "Look" => look(),
        "PasteInto" => paste_into(&paths[0]),
        "Copy" => {
            copy(&paths);
            Ok(())
        }
        "ManageFiles" => file_manager::run(&paths[0]),
        "ReadEverything" => {
            read_everything();
            Ok(())
        }
        _ => panic!("no such job"),
    };
    exit(result.map_or_else(|error| error.code(), |()| S_OK).0);
}

/// Tries again while another program has the clipboard open. Windows itself does that after each
/// change, for its clipboard history.
pub fn once_it_is_free<T, E: std::fmt::Debug>(
    mut ask: impl FnMut() -> std::result::Result<T, E>,
) -> T {
    for _ in 0..100 {
        if let Ok(answer) = ask() {
            return answer;
        }
        thread::sleep(Duration::from_millis(50));
    }
    ask().unwrap()
}

fn look() -> Result<()> {
    let (object, _) = files_on_clipboard()?;
    let no_file = format(CFSTR_FILECONTENTS, -1, TYMED_ISTREAM);
    let contents = unsafe { object.GetData(&raw const no_file) };
    assert!(contents.is_err());
    Ok(())
}

fn copy(paths: &[PathBuf]) {
    let mut clipboard = arboard::Clipboard::new().unwrap();
    // The library leaves on it what was there.
    once_it_is_free(|| clipboard.clear());
    once_it_is_free(|| clipboard.set().file_list(paths));
}

fn read_everything() {
    once_it_is_free(|| unsafe { OpenClipboard(Some(window())) });
    let mut format = unsafe { EnumClipboardFormats(0) };
    while format != 0 {
        // Not every format has something to read.
        let _ = unsafe { GetClipboardData(format) };
        format = unsafe { EnumClipboardFormats(format) };
    }
    unsafe { CloseClipboard() }.unwrap();
}

fn files_on_clipboard() -> Result<(IDataObject, Vec<FILEDESCRIPTORW>)> {
    unsafe { OleInitialize(None) }?;
    let object = once_it_is_free(|| unsafe { OleGetClipboard() });
    let list = format(CFSTR_FILEDESCRIPTORW, -1, TYMED_HGLOBAL);
    let mut list = unsafe { object.GetData(&raw const list) }?;
    let bytes = copy_of(unsafe { list.u.hGlobal });
    unsafe { ReleaseStgMedium(&raw mut list) };

    let (count, files) = bytes.split_first_chunk::<4>().unwrap();
    let (files, _) = files.as_chunks::<{ size_of::<FILEDESCRIPTORW>() }>();
    let files = files
        .iter()
        .map(|file| unsafe { file.as_ptr().cast::<FILEDESCRIPTORW>().read_unaligned() });
    // The memory may be longer than what is in it.
    let files = files.take(u32::from_le_bytes(*count) as usize).collect();
    Ok((object, files))
}

fn format(name: PCWSTR, index: i32, medium: TYMED) -> FORMATETC {
    FORMATETC {
        cfFormat: unsafe { RegisterClipboardFormatW(name) } as u16,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: index,
        tymed: medium.0 as u32,
    }
}

pub fn copy_of(memory: HGLOBAL) -> Vec<u8> {
    unsafe {
        let bytes = std::slice::from_raw_parts(GlobalLock(memory).cast(), GlobalSize(memory));
        let bytes = bytes.to_vec();
        let _ = GlobalUnlock(memory);
        bytes
    }
}

fn paste_into(folder: &Path) -> Result<()> {
    let (object, files) = files_on_clipboard()?;
    for (index, file) in files.iter().enumerate() {
        let name = file.cFileName;
        let end = name.iter().position(|unit| *unit == 0).unwrap();
        let path = folder.join(String::from_utf16(&name[..end]).unwrap());
        if file.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
            std::fs::create_dir(path)?;
            continue;
        }
        let contents = format(
            CFSTR_FILECONTENTS,
            i32::try_from(index).unwrap(),
            TYMED_ISTREAM,
        );
        let mut contents = unsafe { object.GetData(&raw const contents) }?;
        let stream = unsafe { (*contents.u.pstm).clone() }.unwrap();
        let result = save(&stream, file, &path);
        drop(stream);
        unsafe { ReleaseStgMedium(&raw mut contents) };
        result?;
    }
    Ok(())
}

fn save(stream: &IStream, file: &FILEDESCRIPTORW, path: &Path) -> Result<()> {
    let size = u64::from(file.nFileSizeHigh) << 32 | u64::from(file.nFileSizeLow);
    let mut about = STATSTG::default();
    unsafe { stream.Stat(&raw mut about, STATFLAG_NONAME) }?;
    if about.cbSize != size {
        return Err(ERROR_INVALID_DATA.into());
    }
    let mut target = std::fs::File::create(path)?;
    let mut buffer = vec![0u8; 256 * 1024];
    loop {
        let mut read = 0;
        let (place, length) = (buffer.as_mut_ptr().cast(), buffer.len() as u32);
        let result = unsafe { stream.Read(place, length, Some(&raw mut read)) };
        result.ok()?;
        target.write_all(&buffer[..read as usize])?;
        if result == S_FALSE || read == 0 {
            break;
        }
    }
    if file.dwFlags & FD_WRITESTIME.0 as u32 != 0 {
        target.set_modified(time_of(file.ftLastWriteTime))?;
    }
    Ok(())
}

/// Windows counts in steps of 100 nanoseconds, from 1601 on.
fn time_of(time: FILETIME) -> SystemTime {
    let steps = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    let from_1601_to_1970 = Duration::from_secs(11_644_473_600);
    UNIX_EPOCH + Duration::from_micros(steps / 10) - from_1601_to_1970
}
