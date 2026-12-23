//! Records and plays sound with PipeWire.

use std::sync::Arc;

use cdrp_application::CancellationToken;
use cdrp_application::ports::{SoundError, SoundPlayer, SoundRecorder};
use cdrp_application::sound::{SoundBuffer, SoundIntake};

pub struct PipeWireRecorder;

impl SoundRecorder for PipeWireRecorder {
    fn record(&self, _to: SoundIntake, _stop: &CancellationToken) -> Result<(), SoundError> {
        Err(SoundError("not written yet".to_owned()))
    }
}

pub struct PipeWirePlayer;

impl SoundPlayer for PipeWirePlayer {
    fn play(&self, _from: Arc<SoundBuffer>, _stop: &CancellationToken) -> Result<(), SoundError> {
        Err(SoundError("not written yet".to_owned()))
    }
}
