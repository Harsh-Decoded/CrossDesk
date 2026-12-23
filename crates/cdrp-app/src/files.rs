//! Files on their way in the sessions that are running, in both directions.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use cdrp_application::SessionError;
use cdrp_application::ports::{OutgoingFile, TransferUpdate};
use cdrp_application::viewer::ViewerSession;
use cdrp_domain::{SessionId, TransferId};
use cdrp_presentation::{FileRow, Presenter, Side};
use cdrp_storage::open_outgoing_file;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::sharing::session_id;
use crate::{App, AppListener};

pub(crate) struct Files {
    presenter: Arc<Presenter>,
    listener: Arc<dyn AppListener>,
    /// The oldest first.
    rows: Mutex<Vec<FileRow>>,
}

impl Files {
    pub fn new(presenter: Arc<Presenter>, listener: Arc<dyn AppListener>) -> Self {
        Self {
            presenter,
            listener,
            rows: Mutex::default(),
        }
    }

    pub fn update(&self, update: &TransferUpdate, side: Side) {
        let row = self.presenter.file(update, side);
        if let Ok(mut rows) = self.rows.lock() {
            match rows.iter_mut().find(|known| known.id == row.id) {
                Some(known) => *known = row.clone(),
                None => rows.push(row.clone()),
            }
        }
        self.listener.file(&row);
    }

    pub fn list(&self) -> Vec<FileRow> {
        self.rows
            .lock()
            .map(|rows| rows.clone())
            .unwrap_or_default()
    }

    pub fn forget_session(&self, session: SessionId) {
        let session = session.to_string();
        self.keep_only(|row| row.session_id != session);
    }

    fn keep_only(&self, wanted: impl Fn(&FileRow) -> bool) {
        if let Ok(mut rows) = self.rows.lock() {
            rows.retain(wanted);
        }
    }
}

impl App {
    /// Takes the line of a file that is no longer on its way off the screen.
    pub fn close_file(&self, file_id: &str) {
        self.files.keep_only(|row| row.id != file_id);
        self.listener.changed();
    }

    /// Where a received file was saved.
    pub fn received_file(&self, file_id: &str) -> Option<PathBuf> {
        let rows = self.files.list();
        let row = rows.into_iter().find(|row| row.id == file_id)?;
        row.path.map(PathBuf::from)
    }

    /// Sends a file to a person who is connected to this device. Ends when the file is there.
    pub async fn send_to_person(&self, session: &str, path: &Path) -> AppResult<()> {
        let id = session_id(session)?;
        let host = self.host().ok_or(AppError::SessionOver)?;
        let file = open(path).await?;
        sent(host.send_file(&id, file).await)
    }

    /// Stops a file to or from a person who is connected to this device.
    pub fn stop_file(&self, file_id: &str) {
        if let (Some(host), Some(id)) = (self.host(), transfer_id(file_id)) {
            host.stop_transfer(&id);
        }
    }
}

/// Sends a file to the device that `session` is connected to. Ends when the file is there.
pub async fn send_file(session: &ViewerSession, path: &Path) -> AppResult<()> {
    let file = open(path).await?;
    sent(session.send_file(file).await)
}

/// Stops a file to or from the device that `session` is connected to.
pub fn stop_file(session: &ViewerSession, file_id: &str) {
    if let Some(id) = transfer_id(file_id) {
        session.stop_transfer(&id);
    }
}

async fn open(path: &Path) -> AppResult<OutgoingFile> {
    open_outgoing_file(path)
        .await
        .map_err(|error| AppError::failed("This file cannot be opened.", error))
}

/// Most problems are already told on the line of the file.
fn sent(result: Result<(), SessionError>) -> AppResult<()> {
    match result {
        Err(SessionError::UnknownSession) => Err(AppError::SessionOver),
        Err(SessionError::NotPermitted) => {
            Err(AppError::invalid("Files are not allowed in this session."))
        }
        Ok(()) | Err(_) => Ok(()),
    }
}

fn transfer_id(text: &str) -> Option<TransferId> {
    Uuid::parse_str(text).ok().map(TransferId::from_uuid)
}
