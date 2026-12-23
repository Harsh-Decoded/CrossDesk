//! What a window needs before it can draw anything.

use std::sync::Arc;

use cdrp_domain::Platform;
use cdrp_platform::SystemClock;
use cdrp_presentation::{Brand, Look, Presenter, Theme, Words, cannot_start};
use cdrp_storage::BrandFolder;
use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State};

use crate::error::{CommandError, CommandResult};
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Start {
    look: Look,
    words: Words,
    /// "windows" or "linux"
    platform: &'static str,
    version: String,
    theme: Theme,
    fonts: Vec<Font>,
    /// The app can also be reached before anyone signs in.
    has_sign_in_access: bool,
    /// The app could not start: show only this.
    problem: Option<String>,
}

/// A font from the brand folder. [`get_font`] returns its file.
#[derive(Debug, Serialize)]
struct Font {
    family: String,
    /// 0 is a font with every weight.
    weight: u16,
}

/// Reads the brand of the company that gives out this app. With a mistake in its files the app
/// still works, but looks like CrossDesk.
pub fn presenter() -> Arc<Presenter> {
    let brand = Brand::load(&BrandFolder::installed()).unwrap_or_else(|error| {
        tracing::warn!(%error, "the brand is not used");
        Brand::default()
    });
    Arc::new(Presenter::new(
        brand,
        Platform::current(),
        Arc::new(SystemClock),
    ))
}

#[tauri::command]
pub fn get_start(app: AppHandle, presenter: State<'_, Arc<Presenter>>) -> Start {
    let state = app.try_state::<AppState>();
    let brand = presenter.brand();
    Start {
        look: presenter.look(),
        words: presenter.words(),
        platform: Platform::current().as_str(),
        version: app.package_info().version.to_string(),
        theme: state
            .as_ref()
            .map(|state| state.app.settings().theme)
            .unwrap_or_default(),
        fonts: brand
            .font_files
            .iter()
            .map(|font| Font {
                family: font.family.clone(),
                weight: font.weight,
            })
            .collect(),
        has_sign_in_access: cfg!(target_os = "windows"),
        problem: state.is_none().then(|| cannot_start(brand)),
    }
}

#[tauri::command]
pub fn get_font(presenter: State<'_, Arc<Presenter>>, index: usize) -> CommandResult<Response> {
    presenter
        .brand()
        .font_files
        .get(index)
        .map(|font| Response::new(font.data.clone()))
        .ok_or_else(|| CommandError::new("There is no such font."))
}
