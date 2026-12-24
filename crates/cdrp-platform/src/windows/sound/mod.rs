//! Records and plays sound with WASAPI, on the standard output of Windows.
//!
//! That output changes: headphones are plugged in, a person chooses another one, an app takes it for
//! itself. A stream of Windows does not follow, so a new one is opened then.

mod pace;
mod user;
mod wasapi;

use std::sync::Arc;
use std::time::{Duration, Instant};

use cdrp_application::CancellationToken;
use cdrp_application::ports::{SoundError, SoundPlayer, SoundRecorder};
use cdrp_application::sound::{SoundBuffer, SoundIntake};
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Media::Audio::{
    AUDCLNT_E_DEVICE_IN_USE, AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_E_ENDPOINT_CREATE_FAILED,
    AUDCLNT_E_RESOURCES_INVALIDATED, AUDCLNT_E_SERVICE_NOT_RUNNING,
};
use windows::core::{Error, HRESULT, Result as WindowsResult};

use pace::{LOOK_AGAIN, Lookout, Pauses, last_silence, wait_unless_stopped};
use wasapi::{Outputs, Playing, Recording, SoundPriority};

/// Windows can make samples of 1 and -1 out of silence when it converts it. Nobody hears them, but
/// they would be sent for as long as an app plays silence. Chrome Remote Desktop has the same limit.
const ROUNDING_NOISE: u16 = 2;

pub struct WasapiRecorder;

impl SoundRecorder for WasapiRecorder {
    fn record(&self, mut to: SoundIntake, stop: &CancellationToken) -> Result<(), SoundError> {
        follow_standard_output(stop, |outputs| {
            if !user::is_at_the_screen() {
                wait_unless_stopped(LOOK_AGAIN, stop);
                return Ok(());
            }
            let ended = record_one_output(outputs, &mut to, stop);
            to.sound(&last_silence());
            if matches!(&ended, Err(error) if Trouble::of(error.code()) == Trouble::NoOutput) {
                to.no_output();
            }
            ended
        })
    }
}

pub struct WasapiPlayer;

impl SoundPlayer for WasapiPlayer {
    fn play(&self, from: Arc<SoundBuffer>, stop: &CancellationToken) -> Result<(), SoundError> {
        follow_standard_output(stop, |outputs| play_on_one_output(outputs, &from, stop))
    }
}

/// Ends when `stop` fires, another output became the standard one or another user is at the screen,
/// or with an error.
fn record_one_output(
    outputs: &Outputs,
    to: &mut SoundIntake,
    stop: &CancellationToken,
) -> WindowsResult<()> {
    let recording = Recording::open(outputs)?;
    let mut pauses = Pauses::since(Instant::now());
    let mut lookout = Lookout::since(Instant::now());
    let mut samples = Vec::new();
    while !stop.is_cancelled() {
        recording.wait()?;
        while recording.next(&mut samples)? {
            remove_rounding_noise(&mut samples);
            to.sound(&samples);
            pauses.heard_something(Instant::now());
        }
        // Not before: a recording that opens and breaks at once does not work.
        to.output_found();
        to.sound(&pauses.silence(Instant::now()));
        if lookout.is_due(Instant::now())
            && !(recording.is_on_standard_output() && user::is_at_the_screen())
        {
            break;
        }
    }
    Ok(())
}

/// Ends when `stop` fires or another output became the standard one, or with an error.
fn play_on_one_output(
    outputs: &Outputs,
    from: &SoundBuffer,
    stop: &CancellationToken,
) -> WindowsResult<()> {
    let playing = Playing::open(outputs)?;
    let mut lookout = Lookout::since(Instant::now());
    let mut samples = Vec::new();
    while !stop.is_cancelled() {
        samples.resize(playing.room()?, 0);
        from.fill(&mut samples);
        playing.play(&samples)?;
        // Here Windows has the most to play, so there is time to look.
        if lookout.is_due(Instant::now()) && !playing.is_on_standard_output() {
            break;
        }
        playing.wait()?;
    }
    Ok(())
}

/// Calls `use_output` again and again until `stop` fires. Only an error that does not pass by itself
/// is returned.
fn follow_standard_output(
    stop: &CancellationToken,
    mut use_output: impl FnMut(&Outputs) -> WindowsResult<()>,
) -> Result<(), SoundError> {
    let outputs = Outputs::new().map_err(sound_error)?;
    let _priority = SoundPriority::start();
    let mut last_error = None;
    while !stop.is_cancelled() {
        let Err(error) = use_output(&outputs) else {
            last_error = None;
            continue;
        };
        let Some(wait) = Trouble::of(error.code()).wait() else {
            return Err(sound_error(error));
        };
        if last_error.replace(error.code()) != Some(error.code()) {
            tracing::info!(%error, "the standard sound output cannot be used now, trying again");
        }
        wait_unless_stopped(wait, stop);
    }
    Ok(())
}

fn sound_error(error: Error) -> SoundError {
    SoundError(error.to_string())
}

/// What an error of Windows means for the sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trouble {
    /// There are no loudspeakers and no headphones, or the sound service of Windows is off.
    NoOutput,
    /// The output was taken away or changed, or another app has it for itself.
    Passing,
    Lasting,
}

impl Trouble {
    fn of(code: HRESULT) -> Self {
        match code {
            AUDCLNT_E_SERVICE_NOT_RUNNING => Self::NoOutput,
            code if code == ERROR_NOT_FOUND.to_hresult() => Self::NoOutput,
            AUDCLNT_E_DEVICE_INVALIDATED
            | AUDCLNT_E_DEVICE_IN_USE
            | AUDCLNT_E_ENDPOINT_CREATE_FAILED
            | AUDCLNT_E_RESOURCES_INVALIDATED => Self::Passing,
            _ => Self::Lasting,
        }
    }

    /// How long to wait before the next try.
    const fn wait(self) -> Option<Duration> {
        match self {
            Self::NoOutput => Some(Duration::from_secs(1)),
            Self::Passing => Some(Duration::from_millis(250)),
            Self::Lasting => None,
        }
    }
}

fn remove_rounding_noise(samples: &mut [i16]) {
    if samples
        .iter()
        .all(|sample| sample.unsigned_abs() <= ROUNDING_NOISE)
    {
        samples.fill(0);
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::E_OUTOFMEMORY;
    use windows::Win32::Media::Audio::AUDCLNT_E_UNSUPPORTED_FORMAT;

    use super::*;

    #[test]
    fn without_an_output_it_waits_for_one() {
        // What Windows says when there is no sound card.
        assert_eq!(
            Trouble::of(HRESULT(0x8007_0490_u32 as i32)),
            Trouble::NoOutput
        );
        assert_eq!(
            Trouble::of(AUDCLNT_E_SERVICE_NOT_RUNNING),
            Trouble::NoOutput
        );
    }

    #[test]
    fn an_output_that_was_taken_away_is_opened_again() {
        for code in [AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_E_DEVICE_IN_USE] {
            assert!(Trouble::of(code).wait().is_some());
        }
    }

    #[test]
    fn what_does_not_pass_is_an_error() {
        for code in [AUDCLNT_E_UNSUPPORTED_FORMAT, E_OUTOFMEMORY] {
            assert_eq!(Trouble::of(code).wait(), None);
        }
    }

    #[test]
    fn silence_stays_silent_and_quiet_sound_stays_sound() {
        let mut silence = [0, 1, -1, 2, -2];
        remove_rounding_noise(&mut silence);
        assert_eq!(silence, [0; 5]);

        let mut quiet = [1, -1, 3, 0];
        remove_rounding_noise(&mut quiet);
        assert_eq!(quiet, [1, -1, 3, 0]);
    }
}
