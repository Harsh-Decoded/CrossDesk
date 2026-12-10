//! Acts like the phone apps from a terminal, for scenario tests on a desktop. It drives
//! `CrossDeskCore` exactly as Android and iOS do.
//!
//!   phone prepare-host <data folder> <password>   gives a host its unattended password
//!   phone connect <address> [password]            connects like the Connect button
//!
//! While connected it prints what the app would show, one line each: `awaiting <code>`,
//! `live`, `picture`, `ended <reason>`, `failed <message>`, `cancelled`. It reads `cancel`
//! (the Cancel and Disconnect buttons) from standard input, and stays open, like the app,
//! until standard input closes.
#![allow(clippy::print_stdout)]

use std::error::Error;
use std::io::BufRead;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crossdesk_ffi::{
    CrossDeskCore, FfiAuthMethod, FfiError, FfiFrame, FfiViewerEvent, ViewerListener,
};

/// Prints what the phone app would show.
#[derive(Default)]
struct Screen {
    saw_picture: AtomicBool,
}

impl ViewerListener for Screen {
    fn on_frame(&self, _frame: FfiFrame) {
        if !self.saw_picture.swap(true, Ordering::SeqCst) {
            println!("picture");
        }
    }

    fn on_event(&self, event: FfiViewerEvent) {
        match event {
            FfiViewerEvent::AwaitingApproval { short_auth_code } => {
                println!("awaiting {short_auth_code}");
            }
            FfiViewerEvent::Disconnected { reason } => println!("ended {reason}"),
            _ => {}
        }
    }
}

fn prepare_host(folder: &str, password: &str) -> Result<(), Box<dyn Error>> {
    let host = CrossDeskCore::new(folder.to_owned(), "Host".to_owned(), None)?;
    host.set_unattended_password(password.to_owned())?;
    Ok(())
}

fn connect(address: &str, password: Option<&str>) -> Result<(), Box<dyn Error>> {
    let folder = tempfile::tempdir()?;
    let phone = CrossDeskCore::new(folder.path().display().to_string(), "Phone".into(), None)?;
    let buttons = Arc::clone(&phone);
    let input = std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if line.trim() == "cancel" {
                buttons.disconnect();
            }
        }
    });

    let method = match password {
        Some(_) => FfiAuthMethod::Password,
        None => FfiAuthMethod::Attended,
    };
    let screen = Arc::new(Screen::default());
    match phone.connect(
        address.to_owned(),
        method,
        password.map(str::to_owned),
        false,
        screen,
    ) {
        Ok(session) => {
            println!("live");
            while session.is_active() {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        Err(FfiError::Cancelled) => println!("cancelled"),
        Err(error) => println!("failed {error}"),
    }
    // The app stays open after Cancel. Quitting at once could stop the connection before
    // its goodbye reaches the host, and the host would only notice after the idle timeout.
    let _ = input.join();
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["prepare-host", folder, password] => prepare_host(folder, password),
        ["connect", address] => connect(address, None),
        ["connect", address, password] => connect(address, Some(password)),
        _ => Err(
            "usage: phone prepare-host <folder> <password> | connect <address> [password]".into(),
        ),
    }
}
