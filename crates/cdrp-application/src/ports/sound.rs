//! Recording and playing sound.

use std::sync::Arc;

use thiserror::Error;

use crate::CancellationToken;
use crate::sound::{SoundBuffer, SoundIntake};

#[derive(Debug, Error)]
#[error("{0}")]
pub struct SoundError(pub String);

/// Records what this device plays on its standard output, all apps together. It never opens a
/// microphone or another input, also not when the system offers one in place of the output.
pub trait SoundRecorder: Send + Sync {
    /// Gives everything to `to` until `stop` fires. Runs on a thread of its own, so it may wait.
    ///
    /// It follows the standard output when that changes. Without one it says so with
    /// [`SoundIntake::no_output`] and waits until there is one. An error means that it cannot go
    /// on; it is called again after a while.
    fn record(&self, to: SoundIntake, stop: &CancellationToken) -> Result<(), SoundError>;
}

/// Plays the sound of another device on the standard output of this one.
pub trait SoundPlayer: Send + Sync {
    /// Plays what `from` gives until `stop` fires. Runs on a thread of its own, so it may wait.
    ///
    /// It follows the standard output when that changes. An error means that it cannot go on; it
    /// is called again after a while.
    fn play(&self, from: Arc<SoundBuffer>, stop: &CancellationToken) -> Result<(), SoundError>;
}
