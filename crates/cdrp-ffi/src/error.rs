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

// `FfiError` cannot be used for this: UniFFI panics when a "flat" error comes from the app.
/// What the app throws when it cannot do what the core asks for. The reason is for the log.
#[derive(Debug, Error, PartialEq, Eq, uniffi::Error)]
pub enum PhoneError {
    #[error("{reason}")]
    Failed { reason: String },
}

/// For every other exception.
impl From<uniffi::UnexpectedUniFFICallbackError> for PhoneError {
    fn from(error: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Failed {
            reason: error.reason,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UniFfiTag;
    use uniffi::{Lift, Lower};

    #[test]
    fn what_the_app_throws_reaches_the_core() {
        let thrown = PhoneError::Failed {
            reason: "Screen sharing has stopped.".to_owned(),
        };
        let sent = <PhoneError as Lower<UniFfiTag>>::lower(thrown);
        let received = <PhoneError as Lift<UniFfiTag>>::try_lift(sent).unwrap();
        assert_eq!(received.to_string(), "Screen sharing has stopped.");
    }
}
