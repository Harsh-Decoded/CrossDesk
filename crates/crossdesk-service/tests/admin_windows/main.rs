//! A visitor controls the windows of programs that run as administrator, such as Task Manager.
//! Windows drops the input of a normal program there without an error (ADR-016), so only a real
//! Windows can tell whether it works.
//!
//! The tests start a copy of this program as a normal program. It does what the CrossDesk app
//! does with the input of a visitor. Run them as administrator, on a computer without CrossDesk:
//!
//!   cargo test -p crossdesk-service --test admin_windows -- --ignored --test-threads=1
#![cfg(target_os = "windows")]
#![allow(unsafe_code, clippy::unwrap_used)]

mod computer;
mod visitor;

use std::path::{Path, PathBuf};

use computer::{InstalledService, ScaledScreen, TaskManager, run_as_normal_program};

const APP: &str = "app.exe";
/// The app writes here what went wrong, or nothing.
const RESULT: &str = "result.txt";

#[test]
#[ignore = "installs the CrossDesk service and opens Task Manager: needs an administrator"]
fn a_visitor_controls_task_manager_on_a_scaled_screen() {
    let folder = program_folder("with-service");
    let _screen = ScaledScreen::new();
    let _service = InstalledService::start(&folder.join("crossdesk-service.exe"));
    let _task_manager = TaskManager::open();
    assert_eq!(run_app(&folder, "app_beside_task_manager"), "");
}

#[test]
#[ignore = "moves the mouse: needs a desktop"]
fn a_visitor_controls_normal_windows_without_the_service() {
    let folder = program_folder("without-service");
    assert_eq!(run_app(&folder, "app_without_the_service"), "");
}

#[test]
#[ignore = "started by a_visitor_controls_task_manager_on_a_scaled_screen"]
fn app_beside_task_manager() {
    as_the_app(visitor::controls_task_manager);
}

#[test]
#[ignore = "started by a_visitor_controls_normal_windows_without_the_service"]
fn app_without_the_service() {
    as_the_app(visitor::controls_normal_windows);
}

/// The agent only answers programs in its own folder, as the installer puts them there.
fn program_folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let service = env!("CARGO_BIN_EXE_crossdesk-service");
    std::fs::copy(service, folder.join("crossdesk-service.exe")).unwrap();
    std::fs::copy(std::env::current_exe().unwrap(), folder.join(APP)).unwrap();
    folder
}

/// Runs one of the tests above that play the app, and returns what went wrong.
fn run_app(folder: &Path, test: &str) -> String {
    let app = folder.join(APP);
    run_as_normal_program(&format!("\"{}\" {test} --exact --ignored", app.display()));
    std::fs::read_to_string(folder.join(RESULT)).unwrap()
}

fn as_the_app(act: fn() -> Result<(), String>) {
    let program = std::env::current_exe().unwrap();
    if program.ends_with(APP) {
        let result = act().err().unwrap_or_default();
        std::fs::write(program.with_file_name(RESULT), result).unwrap();
    }
}
