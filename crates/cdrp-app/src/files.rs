//! Files on their way in the sessions that are running, in both directions.

use std::collections::HashSet;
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
    lines: Mutex<Lines>,
}

/// One line per file.
#[derive(Default)]
struct Lines {
    /// The oldest first.
    rows: Vec<FileRow>,
    /// Only their files have a line. The last news of a file can come after its session ended.
    running: HashSet<SessionId>,
}

impl Files {
    pub fn new(presenter: Arc<Presenter>, listener: Arc<dyn AppListener>) -> Self {
        Self {
            presenter,
            listener,
            lines: Mutex::default(),
        }
    }

    pub fn session_started(&self, session: SessionId) {
        if let Ok(mut lines) = self.lines.lock() {
            lines.running.insert(session);
        }
    }

    pub fn update(&self, update: &TransferUpdate, side: Side) {
        let row = self.presenter.file(update, side);
        if self.show(update.session_id, &row) {
            self.listener.file(&row);
        }
    }

    /// Returns whether the file has a line now.
    fn show(&self, session: SessionId, row: &FileRow) -> bool {
        let Ok(mut lines) = self.lines.lock() else {
            return false;
        };
        if !lines.running.contains(&session) {
            return false;
        }
        match lines.rows.iter_mut().find(|known| known.id == row.id) {
            Some(known) => *known = row.clone(),
            None => lines.rows.push(row.clone()),
        }
        true
    }

    pub fn list(&self) -> Vec<FileRow> {
        self.lines
            .lock()
            .map(|lines| lines.rows.clone())
            .unwrap_or_default()
    }

    pub fn forget_session(&self, session: SessionId) {
        if let Ok(mut lines) = self.lines.lock() {
            lines.running.remove(&session);
            let session = session.to_string();
            lines.rows.retain(|row| row.session_id != session);
        }
    }

    fn close(&self, file_id: &str) {
        if let Ok(mut lines) = self.lines.lock() {
            lines.rows.retain(|row| row.id != file_id);
        }
    }
}

impl App {
    /// Takes the line of a file that is no longer on its way off the screen.
    pub fn close_file(&self, file_id: &str) {
        self.files.close(file_id);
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
