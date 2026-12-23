use thiserror::Error;

/// A problem the person at this device can read and act on.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum AppError {
    /// What was typed or chosen cannot be used.
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Failed(String),
    #[error("That session is over.")]
    SessionOver,
}

impl AppError {
    pub(crate) fn invalid(message: &str) -> Self {
        Self::Invalid(message.to_owned())
    }

    /// The details go to the log, because they are not written for the person.
    pub(crate) fn failed(message: &str, error: impl std::fmt::Display) -> Self {
        tracing::warn!(%error, message);
        Self::Failed(message.to_owned())
    }
}

pub type AppResult<T> = Result<T, AppError>;
