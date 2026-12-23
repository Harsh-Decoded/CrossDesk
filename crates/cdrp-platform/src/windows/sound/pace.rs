//! What sound needs to know about time. No calls to Windows here.

use std::time::{Duration, Instant};

use cdrp_application::CancellationToken;
use cdrp_domain::sound::{CHANNELS, SAMPLE_RATE};

/// So long without sound is a pause. Less can be a computer that is busy.
const SHORTEST_PAUSE: Duration = Duration::from_millis(50);
/// More silence at once is of no use to anybody, for example after the computer slept.
const MOST_SILENCE: Duration = Duration::from_secs(1);
/// How often to look whether another output became the standard one, or another user came.
pub(super) const LOOK_AGAIN: Duration = Duration::from_secs(1);
/// How fast a wait notices that it should stop.
const STOP_CHECK: Duration = Duration::from_millis(50);

/// While nothing plays, Windows records nothing, not even silence. This says how much is missing.
pub(super) struct Pauses {
    known_until: Instant,
}

impl Pauses {
    pub(super) const fn since(now: Instant) -> Self {
        Self { known_until: now }
    }

    pub(super) fn heard_something(&mut self, now: Instant) {
        self.known_until = now;
    }

    /// The silence since the last sound or the last call, if nothing plays.
    pub(super) fn silence(&mut self, now: Instant) -> Vec<i16> {
        let quiet = now.saturating_duration_since(self.known_until);
        if quiet < SHORTEST_PAUSE {
            return Vec::new();
        }
        self.known_until = now;
        silence_of(quiet.min(MOST_SILENCE))
    }
}

/// Tells whoever listens that nothing is missing here, before the recording stops.
pub(super) fn last_silence() -> Vec<i16> {
    silence_of(SHORTEST_PAUSE)
}

fn silence_of(time: Duration) -> Vec<i16> {
    let moments = time.as_millis() as usize * SAMPLE_RATE as usize / 1000;
    vec![0; moments * CHANNELS]
}

/// Says when to look for the standard output again.
pub(super) struct Lookout {
    last: Instant,
}

impl Lookout {
    pub(super) const fn since(now: Instant) -> Self {
        Self { last: now }
    }

    pub(super) fn is_due(&mut self, now: Instant) -> bool {
        let is_due = now.saturating_duration_since(self.last) >= LOOK_AGAIN;
        if is_due {
            self.last = now;
        }
        is_due
    }
}

/// Waits, but not after `stop` fired.
pub(super) fn wait_unless_stopped(time: Duration, stop: &CancellationToken) {
    let until = Instant::now() + time;
    while !stop.is_cancelled() {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return;
        }
        std::thread::sleep(left.min(STOP_CHECK));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_pause_becomes_as_much_silence() {
        let start = Instant::now();
        let mut pauses = Pauses::since(start);
        assert!(pauses.silence(start + ms(49)).is_empty(), "only late");
        let silence = pauses.silence(start + ms(60));
        assert_eq!(silence, vec![0; 60 * 48 * 2]);
        assert!(pauses.silence(start + ms(70)).is_empty(), "already told");
        assert_eq!(pauses.silence(start + ms(110)).len(), 50 * 48 * 2);
    }

    #[test]
    fn there_is_no_silence_while_something_plays() {
        let start = Instant::now();
        let mut pauses = Pauses::since(start);
        for time in (0..1000).step_by(10) {
            pauses.heard_something(start + ms(time));
            assert!(pauses.silence(start + ms(time + 9)).is_empty());
        }
    }

    #[test]
    fn a_computer_that_slept_does_not_make_hours_of_silence() {
        let start = Instant::now();
        let mut pauses = Pauses::since(start);
        let silence = pauses.silence(start + Duration::from_secs(8 * 60 * 60));
        assert_eq!(silence.len(), 48_000 * 2);
    }

    #[test]
    fn the_standard_output_is_looked_for_once_a_second() {
        let start = Instant::now();
        let mut lookout = Lookout::since(start);
        let times = (0..5000).step_by(20).map(|time| start + ms(time));
        assert_eq!(times.filter(|now| lookout.is_due(*now)).count(), 4);
    }

    #[test]
    fn a_wait_ends_when_it_is_stopped() {
        let stop = CancellationToken::new();
        let started = Instant::now();
        wait_unless_stopped(ms(120), &stop);
        assert!(started.elapsed() >= ms(120));

        stop.cancel();
        let started = Instant::now();
        wait_unless_stopped(Duration::from_secs(60), &stop);
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
