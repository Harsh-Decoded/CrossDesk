//! Tray icon: shows how to reach this computer and gives quick actions.

use std::net::SocketAddr;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

use crate::network::reachable_addresses;
use crate::state::AppState;
use crate::windows::reveal_main_window;

const TRAY_ID: &str = "main";
const REFRESH_EVERY: Duration = Duration::from_secs(15);

/// What the tray tells about this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Reachability {
    device_id: String,
    hosting: bool,
    endpoints: Vec<String>,
}

impl Reachability {
    fn read(app: &AppHandle) -> Self {
        let state = app.state::<AppState>();
        let port = state.settings().port;
        Self {
            device_id: state.fingerprint.device_id().to_string(),
            hosting: state.is_hosting(),
            endpoints: reachable_addresses()
                .into_iter()
                .map(|ip| SocketAddr::new(ip, port).to_string())
                .collect(),
        }
    }

    fn status_lines(&self) -> Vec<String> {
        if !self.hosting {
            return vec!["Not accepting connections".to_owned()];
        }
        if self.endpoints.is_empty() {
            return vec!["No network connection".to_owned()];
        }
        self.endpoints.clone()
    }

    fn tooltip(&self) -> String {
        let mut lines = vec![format!("CrossDesk - ID {}", self.device_id)];
        lines.extend(self.status_lines());
        lines.join("\n")
    }
}

fn build_menu(app: &AppHandle, info: &Reachability) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    let id_line = format!("ID  {}", info.device_id);
    menu.append(&MenuItem::new(app, id_line, false, None::<&str>)?)?;
    for line in info.status_lines() {
        menu.append(&MenuItem::new(app, line, false, None::<&str>)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        "open",
        "Open CrossDesk",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "end",
        "End all remote sessions",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?)?;
    Ok(menu)
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let info = Reachability::read(app);
    let mut tray = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip(info.tooltip())
        .menu(&build_menu(app, &info)?)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => reveal_main_window(app),
            "end" => app.state::<AppState>().host.end_all_sessions(),
            "quit" => {
                app.state::<AppState>().stop_hosting();
                app.exit(0);
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    keep_up_to_date(app.clone(), info);
    Ok(())
}

/// Network addresses change (Wi-Fi switch, DHCP), so the tray re-checks now and then.
fn keep_up_to_date(app: AppHandle, mut shown: Reachability) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(REFRESH_EVERY);
            let now = Reachability::read(&app);
            if now != shown {
                show(&app, &now);
                shown = now;
            }
        }
    });
}

/// Updates the tray right away, e.g. after hosting was switched on or off.
pub fn refresh(app: &AppHandle) {
    show(app, &Reachability::read(app));
}

fn show(app: &AppHandle, info: &Reachability) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let _ = tray.set_tooltip(Some(info.tooltip()));
    match build_menu(app, info) {
        Ok(menu) => {
            let _ = tray.set_menu(Some(menu));
        }
        Err(error) => tracing::warn!(%error, "could not update the tray menu"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_lists_id_and_addresses() {
        let info = Reachability {
            device_id: "K7QM-2XAD-4FTR".to_owned(),
            hosting: true,
            endpoints: vec!["192.168.1.24:46464".to_owned()],
        };
        assert_eq!(
            info.tooltip(),
            "CrossDesk - ID K7QM-2XAD-4FTR\n192.168.1.24:46464"
        );
    }

    #[test]
    fn tooltip_says_when_nobody_can_connect() {
        let info = Reachability {
            device_id: "K7QM-2XAD-4FTR".to_owned(),
            hosting: false,
            endpoints: vec!["192.168.1.24:46464".to_owned()],
        };
        assert!(info.tooltip().ends_with("Not accepting connections"));
    }
}
