//! One recording of this device for everybody who listens.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cdrp_domain::SoundProblem;
use tokio::sync::{broadcast, watch};
use tokio_util::sync::CancellationToken;

use crate::ports::{SoundError, SoundRecorder};
use crate::sound::{SharedPacket, SoundIntake};

/// Packets that wait for a viewer whose network is slow: 200 ms. After that the oldest are lost,
/// because late sound is of no use.
const WAITING_PACKETS: usize = 20;
/// Whoever switches the sound off and on again does not start a new recording.
const LINGER: Duration = Duration::from_millis(500);
/// How long to wait after a recording failed.
const RETRY: Duration = Duration::from_secs(5);

pub(super) struct SharedRecording {
    recorder: Arc<dyn SoundRecorder>,
    listeners: watch::Sender<usize>,
    /// The task that records is there. Changes only together with the number of listeners.
    is_running: Mutex<bool>,
    packets: broadcast::Sender<SharedPacket>,
    problem: watch::Sender<Option<SoundProblem>>,
}

/// Somebody who listens, until this is dropped.
pub(super) struct Listening {
    pub packets: broadcast::Receiver<SharedPacket>,
    /// Why there is no sound at the moment.
    pub problem: watch::Receiver<Option<SoundProblem>>,
    recording: Arc<SharedRecording>,
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.recording.listeners.send_modify(|count| *count -= 1);
    }
}

impl SharedRecording {
    pub(super) fn new(recorder: Arc<dyn SoundRecorder>) -> Arc<Self> {
        Arc::new(Self {
            recorder,
            listeners: watch::Sender::new(0),
            is_running: Mutex::new(false),
            packets: broadcast::Sender::new(WAITING_PACKETS),
            problem: watch::Sender::new(None),
        })
    }

    /// Starts to record if nobody listened until now.
    pub(super) fn listen(self: &Arc<Self>) -> Listening {
        let mut is_running = self
            .is_running
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        self.listeners.send_modify(|count| *count += 1);
        if !*is_running {
            *is_running = true;
            self.problem.send_replace(None);
            tokio::spawn(Arc::clone(self).keep_recording());
        }
        Listening {
            packets: self.packets.subscribe(),
            problem: self.problem.subscribe(),
            recording: Arc::clone(self),
        }
    }

    async fn keep_recording(self: Arc<Self>) {
        while !self.ends_now() {
            let stop = CancellationToken::new();
            // Also when this task is thrown away with its runtime.
            let stops_at_the_end = stop.clone().drop_guard();
            let mut recording = tokio::task::spawn_blocking({
                let recorder = Arc::clone(&self.recorder);
                let intake = SoundIntake::new(self.packets.clone(), self.problem.clone());
                move || recorder.record(intake, &stop)
            });
            tokio::select! {
                ended = &mut recording => {
                    let error = match ended {
                        Ok(Ok(())) => SoundError("it ended by itself".to_owned()),
                        Ok(Err(error)) => error,
                        Err(error) => SoundError(error.to_string()),
                    };
                    tracing::warn!(%error, "what this device plays cannot be recorded");
                    self.problem.send_replace(Some(SoundProblem::NotRecorded));
                    let _ = tokio::time::timeout(RETRY, self.nobody_listens()).await;
                }
                () = self.nobody_listens() => {
                    drop(stops_at_the_end);
                    let _ = recording.await;
                }
            }
        }
    }

    /// Whether nobody listens any more. Whoever comes after that starts a new recording.
    fn ends_now(&self) -> bool {
        let mut is_running = self
            .is_running
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *is_running = *self.listeners.borrow() > 0;
        !*is_running
    }

    async fn nobody_listens(&self) {
        let mut listeners = self.listeners.subscribe();
        loop {
            // Never an error: this holds the sender.
            let _ = listeners.wait_for(|count| *count == 0).await;
            let somebody_comes = listeners.wait_for(|count| *count > 0);
            if tokio::time::timeout(LINGER, somebody_comes).await.is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use cdrp_domain::sound::PACKET_SAMPLES;

    use super::*;

    /// Hears a tone all the time.
    #[derive(Default)]
    struct Recorder {
        starts: AtomicUsize,
        running: AtomicUsize,
        is_broken: AtomicBool,
    }

    impl SoundRecorder for Recorder {
        fn record(&self, mut to: SoundIntake, stop: &CancellationToken) -> Result<(), SoundError> {
            self.starts.fetch_add(1, Ordering::SeqCst);
            if self.is_broken.load(Ordering::SeqCst) {
                return Err(SoundError("broken".to_owned()));
            }
            to.output_found();
            self.running.fetch_add(1, Ordering::SeqCst);
            while !stop.is_cancelled() {
                to.sound(&[100; PACKET_SAMPLES]);
                std::thread::sleep(Duration::from_millis(5));
            }
            self.running.fetch_sub(1, Ordering::SeqCst);
            Ok(())
        }
    }

    impl Recorder {
        fn starts(&self) -> usize {
            self.starts.load(Ordering::SeqCst)
        }

        fn is_running(&self) -> bool {
            self.running.load(Ordering::SeqCst) > 0
        }
    }

    fn recording() -> (Arc<Recorder>, Arc<SharedRecording>) {
        let recorder = Arc::new(Recorder::default());
        (Arc::clone(&recorder), SharedRecording::new(recorder))
    }

    async fn sleep(milliseconds: u64) {
        tokio::time::sleep(Duration::from_millis(milliseconds)).await;
    }

    #[tokio::test]
    async fn everybody_shares_one_recording() {
        let (recorder, recording) = recording();
        let (mut first, mut second) = (recording.listen(), recording.listen());
        first.packets.recv().await.unwrap();
        second.packets.recv().await.unwrap();
        assert_eq!(recorder.starts(), 1);

        drop(first);
        sleep(700).await;
        assert!(recorder.is_running(), "the other one still listens");

        drop(second);
        sleep(200).await;
        assert!(recorder.is_running(), "it may be switched on again at once");
        sleep(700).await;
        assert!(!recorder.is_running());
    }

    #[tokio::test]
    async fn switching_off_and_on_again_keeps_the_recording() {
        let (recorder, recording) = recording();
        for _ in 0..20 {
            recording.listen().packets.recv().await.unwrap();
        }
        assert_eq!(recorder.starts(), 1);
        sleep(900).await;
        assert!(!recorder.is_running());
        recording.listen().packets.recv().await.unwrap();
        assert_eq!(recorder.starts(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_failure_is_told_and_tried_again() {
        let (recorder, recording) = recording();
        recorder.is_broken.store(true, Ordering::SeqCst);
        let mut listening = recording.listen();
        let failed = |problem: &Option<_>| *problem == Some(SoundProblem::NotRecorded);
        listening.problem.wait_for(failed).await.unwrap();

        recorder.is_broken.store(false, Ordering::SeqCst);
        listening.problem.wait_for(Option::is_none).await.unwrap();
        listening.packets.recv().await.unwrap();
        assert_eq!(recorder.starts(), 2);
    }
}
