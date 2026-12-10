use thiserror::Error;

/// Error shown to the mobile UI. The message is written for people.
#[derive(Debug, Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum FfiError {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Failed(String),
    /// The connection was stopped, or replaced by a newer one. Not an error to show.
    #[error("Connecting was cancelled.")]
    Cancelled,
}

impl FfiError {
    pub fn failed(error: impl std::fmt::Display) -> Self {
        Self::Failed(error.to_string())
    }
}

// Required so Kotlin/Swift callbacks that throw unexpectedly surface as an error.
impl From<uniffi::UnexpectedUniFFICallbackError> for FfiError {
    fn from(error: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Failed(error.reason)
    }
}
