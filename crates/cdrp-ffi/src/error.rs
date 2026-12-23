use cdrp_app::AppError;
use thiserror::Error;

/// Error shown to the mobile UI. The message is written for people.
#[derive(Debug, Error, PartialEq, Eq, uniffi::Error)]
#[uniffi(flat_error)]
pub enum FfiError {
    /// What was typed or chosen cannot be used.
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Failed(String),
}

impl From<AppError> for FfiError {
    fn from(error: AppError) -> Self {
        match error {
            AppError::Invalid(message) => Self::Invalid(message),
            AppError::Failed(message) => Self::Failed(message),
            AppError::SessionOver => Self::Failed(error.to_string()),
        }
    }
}

// Required so Kotlin/Swift callbacks that throw unexpectedly surface as an error.
impl From<uniffi::UnexpectedUniFFICallbackError> for FfiError {
    fn from(error: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Failed(error.reason)
    }
}
