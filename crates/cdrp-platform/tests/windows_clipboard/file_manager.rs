//! A file manager that copies a file as the Explorer does, one step after the other.
//!
//! It puts an object on the clipboard with OLE, the part of Windows that shares objects between
//! programs. The object belongs to the shell of Windows, as in the Explorer.

use std::io::{BufRead, BufReader, Write, stdin, stdout};
use std::path::Path;
use std::process::{Child, ChildStdout, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    OleFlushClipboard, OleInitialize, OleSetClipboard, OleUninitialize,
};
use windows::Win32::UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW};
use windows::core::{HSTRING, Result};

use crate::another_program::{Job, once_it_is_free, program};

const COPY: &str = "copy";
const HAND_OVER: &str = "hand over";
const GET_STUCK: &str = "get stuck";
const GO_ON: &str = "go on";
const DONE: &str = "done";

pub struct FileManager {
    program: Child,
    answers: BufReader<ChildStdout>,
}

impl FileManager {
    /// A window that shows this file. Nothing is copied yet.
    pub fn open(file: &Path) -> Self {
        let mut program = program(Job::ManageFiles, &[file])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let answers = BufReader::new(program.stdout.take().unwrap());
        Self { program, answers }
    }

    /// Ctrl+C.
    pub fn copy(&mut self) {
        self.ask_for(COPY);
    }

    /// What a program does before it ends, so that its files can still be pasted.
    pub fn hand_over(&mut self) {
        self.ask_for(HAND_OVER);
    }

    /// It answers nobody any more, also not when somebody wants to know what is on the clipboard.
    pub fn get_stuck(&mut self) {
        self.ask_for(GET_STUCK);
    }

    pub fn go_on(&mut self) {
        self.ask_for(GO_ON);
    }

    fn ask_for(&mut self, step: &str) {
        let steps = self.program.stdin.as_mut().unwrap();
        writeln!(steps, "{step}").unwrap();
        // The test library writes lines, too.
        let mut answers = (&mut self.answers).lines().map(|line| line.unwrap());
        assert!(answers.any(|line| line == DONE), "it cannot {step}");
    }

    /// The person closes it.
    pub fn close(mut self) {
        drop(self.program.stdin.take());
        assert!(self.program.wait().unwrap().success());
    }

    /// It crashes.
    pub fn kill(mut self) {
        self.program.kill().unwrap();
        self.program.wait().unwrap();
    }
}

impl Drop for FileManager {
    fn drop(&mut self) {
        // It may have ended already.
        let _ = self.program.kill();
    }
}

/// Runs in the other program until nobody asks for a step any more.
pub fn run(file: &Path) -> Result<()> {
    let (step, steps) = mpsc::channel();
    thread::spawn(move || {
        for line in stdin().lines() {
            step.send(line.unwrap()).unwrap();
        }
    });
    unsafe { OleInitialize(None) }?;
    let mut is_stuck = false;
    loop {
        match steps.recv_timeout(Duration::from_millis(5)) {
            Ok(step) => {
                is_stuck = step == GET_STUCK;
                take_step(&step, file)?;
                writeln!(stdout(), "\n{DONE}")?;
            }
            // Who reads the clipboard waits for an answer of the object on it.
            Err(RecvTimeoutError::Timeout) if is_stuck => {}
            Err(RecvTimeoutError::Timeout) => dispatch_messages(),
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    unsafe { OleUninitialize() };
    Ok(())
}

fn take_step(step: &str, file: &Path) -> Result<()> {
    match step {
        COPY => {
            let object = object_for(file)?;
            once_it_is_free(|| unsafe { OleSetClipboard(&object) });
        }
        HAND_OVER => once_it_is_free(|| unsafe { OleFlushClipboard() }),
        GET_STUCK | GO_ON => {}
        _ => panic!("no such step"),
    }
    Ok(())
}

fn object_for(file: &Path) -> Result<IDataObject> {
    let path = HSTRING::from(file.as_os_str());
    unsafe {
        let file: IShellItem = SHCreateItemFromParsingName(&path, None)?;
        file.BindToHandler(None, &BHID_DataObject)
    }
}

fn dispatch_messages() {
    let mut message = MSG::default();
    unsafe {
        while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&raw const message);
        }
    }
}
