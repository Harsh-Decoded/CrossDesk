//! Windows: connecting before anyone signs in. The service that allows it only knows what it is
//! told, so whatever takes the right away here must reach it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cdrp_app::{AppError, Change, NewPassword, SignInService};
use cdrp_presentation::{Access, Brand, Purpose};
use cdrp_storage::{AppPaths, AppSettings, SettingsStore};
use support::{ALL_RIGHTS, Device, PASSWORD, Setup};
use tempfile::TempDir;
use zeroize::Zeroizing;

/// Keeps the settings it was given, like the real one.
#[derive(Default)]
struct Service {
    copy: Mutex<Option<AppSettings>>,
    is_away: AtomicBool,
}

impl Service {
    fn answer(&self) -> io::Result<()> {
        if self.is_away.load(Ordering::Relaxed) {
            return Err(io::ErrorKind::NotConnected.into());
        }
        Ok(())
    }

    fn lets_in(&self) -> bool {
        self.copy.lock().unwrap().is_some()
    }
}

impl SignInService for Service {
    fn copy(&self, files: &AppPaths) -> io::Result<()> {
        self.answer()?;
        let settings = SettingsStore::new(files.settings_file()).load().unwrap();
        *self.copy.lock().unwrap() = Some(settings);
        Ok(())
    }

    fn delete_copies(&self) -> io::Result<()> {
        self.answer()?;
        *self.copy.lock().unwrap() = None;
        Ok(())
    }
}

fn device(folder: TempDir, purpose: Purpose, service: &Arc<Service>) -> Device {
    let brand = Brand {
        purpose,
        ..Brand::default()
    };
    Device::with(
        "Front desk PC",
        Setup {
            folder,
            brand,
            sign_in_service: Some(service.clone()),
            ..Setup::default()
        },
    )
}

fn password() -> Option<NewPassword> {
    Some(NewPassword {
        password: Zeroizing::new(PASSWORD.to_owned()),
        rights: ALL_RIGHTS,
    })
}

/// A device that people can connect to before anyone signs in.
fn open_before_sign_in() -> (Device, Arc<Service>) {
    let service = Arc::new(Service::default());
    let desk = device(tempfile::tempdir().unwrap(), Purpose::Both, &service);
    desk.app
        .set_access(Access::AskOrPassword, password())
        .unwrap();
    desk.app.change(Change::SignInAccess(true)).unwrap();
    assert!(service.lets_in());
    (desk, service)
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_password_or_with_nobody_the_sign_in_screen_is_closed_too() {
    for closed in [Access::Ask, Access::Nobody] {
        let (desk, service) = open_before_sign_in();
        desk.app.set_access(closed, None).unwrap();
        assert!(!service.lets_in(), "{closed:?}");
        assert!(!desk.app.settings().sign_in_copies);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sign_in_screen_follows_every_change() {
    let (desk, service) = open_before_sign_in();
    desk.app
        .change(Change::DeviceName("Reception".to_owned()))
        .unwrap();
    let copied = service.copy.lock().unwrap().clone().unwrap();
    assert_eq!(copied.device_name, "Reception");

    desk.app.change(Change::SignInAccess(false)).unwrap();
    assert!(!service.lets_in());
    let switched: Vec<String> = desk
        .overview()
        .activity
        .rows
        .into_iter()
        .map(|row| row.note)
        .filter(|note| note == "Connect before anyone signs in")
        .collect();
    assert_eq!(switched.len(), 2, "on and off are both in the activity");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_that_does_not_answer_is_told_later() {
    let (desk, service) = open_before_sign_in();
    service.is_away.store(true, Ordering::Relaxed);
    let not_told = desk.app.set_access(Access::Ask, None);
    assert!(
        matches!(&not_told, Err(AppError::Failed(text)) if text.contains("sign-in screen")),
        "{not_told:?}"
    );
    assert_eq!(desk.overview().access.choice, Access::Ask);
    assert!(service.lets_in(), "it is away");

    service.is_away.store(false, Ordering::Relaxed);
    let Device { app, folder, .. } = desk;
    drop(app);
    device(folder, Purpose::Both, &service);
    assert!(!service.lets_in(), "told when the app started again");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_switch_shows_what_is_true() {
    let (desk, service) = open_before_sign_in();
    service.is_away.store(true, Ordering::Relaxed);
    assert!(desk.app.change(Change::SignInAccess(false)).is_err());
    assert!(desk.overview().access.sign_in_access, "it is still on");

    let elsewhere = Device::new("Not Windows");
    assert!(elsewhere.app.change(Change::SignInAccess(true)).is_err());
    elsewhere
        .app
        .set_access(Access::AskOrPassword, password())
        .unwrap();
    assert!(elsewhere.app.change(Change::SignInAccess(true)).is_err());
    assert!(!elsewhere.overview().access.sign_in_access);
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_of_1_3_2_without_a_password_close_the_sign_in_screen() {
    let folder = tempfile::tempdir().unwrap();
    let old = r#"{"sign_in_access": true, "hosting_enabled": true}"#;
    std::fs::write(folder.path().join("settings.json"), old).unwrap();
    let service = Arc::new(Service::default());
    *service.copy.lock().unwrap() = Some(AppSettings::default());

    let desk = device(folder, Purpose::Both, &service);
    assert!(!service.lets_in());
    assert!(!desk.overview().access.sign_in_access);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_that_only_connects_closes_the_sign_in_screen() {
    let (desk, service) = open_before_sign_in();
    let Device { app, folder, .. } = desk;
    drop(app);
    assert!(service.lets_in(), "closing the app changes nothing");
    device(folder, Purpose::Connect, &service);
    assert!(!service.lets_in());
}

#[tokio::test(flavor = "multi_thread")]
async fn two_changes_at_the_same_time_are_both_kept() {
    let desk = Device::new("Front desk PC");
    desk.app
        .set_access(Access::AskOrPassword, password())
        .unwrap();
    let app = &desk.app;
    for round in 0..30 {
        let name = format!("Reception {round}");
        std::thread::scope(|scope| {
            let choice = [Access::Nobody, Access::AskOrPassword][round % 2];
            scope.spawn(move || app.set_access(choice, None).unwrap());
            app.change(Change::DeviceName(name.clone())).unwrap();
        });
        let saved = SettingsStore::new(app.paths().settings_file())
            .load()
            .unwrap();
        assert_eq!(saved.device_name, name);
        assert_eq!(saved.hosting_enabled, round % 2 == 1);
    }
}
