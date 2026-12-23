use cdrp_app::AppError;
use serde::Serialize;

/// A problem that a screen shows, in words for the person using the app.
#[derive(Debug, Serialize)]
pub struct CommandError(String);

impl CommandError {
    pub fn new(message: &str) -> Self {
        Self(message.to_owned())
    }

    /// The details go to the log, because they are not written for the person.
    pub fn failed(message: &str, error: impl std::fmt::Display) -> Self {
        tracing::warn!(%error, message);
        Self::new(message)
    }
}

impl From<AppError> for CommandError {
    fn from(error: AppError) -> Self {
        Self(error.to_string())
    }
}

pub type CommandResult<T> = Result<T, CommandError>;
