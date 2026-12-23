//! Records and plays sound with WASAPI.

use std::sync::Arc;

use cdrp_application::CancellationToken;
use cdrp_application::ports::{SoundError, SoundPlayer, SoundRecorder};
use cdrp_application::sound::{SoundBuffer, SoundIntake};

pub struct WasapiRecorder;

impl SoundRecorder for WasapiRecorder {
    fn record(&self, _to: SoundIntake, _stop: &CancellationToken) -> Result<(), SoundError> {
        Err(SoundError("not written yet".to_owned()))
    }
}

pub struct WasapiPlayer;

impl SoundPlayer for WasapiPlayer {
    fn play(&self, _from: Arc<SoundBuffer>, _stop: &CancellationToken) -> Result<(), SoundError> {
        Err(SoundError("not written yet".to_owned()))
    }
}
