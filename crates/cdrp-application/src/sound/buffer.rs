//! Evens out how sound comes in.
//!
//! Packets come over the network a little early or a little late, and the clock of the other
//! device is never exactly as fast as the one that plays here. So a little sound always waits. If
//! more waits than needed, it is played faster by an amount that nobody hears, and slower if less
//! does. Sound that comes far too late is left out: the delay must not grow.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

use cdrp_domain::sound::{CHANNELS, PACKET_SAMPLES, SAMPLE_RATE};

/// The samples of one moment, left and right.
type Moment = [i16; CHANNELS];

const fn moments(milliseconds: usize) -> usize {
    SAMPLE_RATE as usize / 1000 * milliseconds
}

/// How much sound waits. More, if that was not enough on this network.
const LEAST_WAITING: usize = moments(60);
const MOST_WAITING: usize = moments(200);
/// Added each time that the sound came too late.
const MORE_AFTER_A_GAP: usize = moments(20);
/// Given back after [`QUIET_TIME`] without a gap.
const LESS_AFTER_QUIET: usize = moments(10);
const QUIET_TIME: usize = moments(30_000);
/// If waiting for [`MOST_WAITING`] did not help so many times, each soon after the one before, the
/// network is too slow for sound.
const HOPELESS: usize = 3;
const SOON: usize = moments(5000);
/// If so much more waits than should, the oldest is left out.
const TOO_MUCH: usize = moments(100);
/// Room for the most that waits and one more packet, so that no memory is needed later.
const ROOM: usize = MOST_WAITING + TOO_MUCH + PACKET_SAMPLES / CHANNELS;

/// How fast the speed follows what waits: a wrong amount is gone after about this time.
const CORRECTION_TIME: f64 = 10.0 * SAMPLE_RATE as f64;
/// The number that waits jumps with each packet. Its average over this time counts.
const AVERAGE_TIME: f64 = 2.0 * SAMPLE_RATE as f64;
/// Half a percent faster or slower is a twelfth of a semitone.
const MOST_CORRECTION: f64 = 0.005;

/// Sound on its way from the network, which puts it in, to a player, which takes it out.
pub struct SoundBuffer {
    waiting: Mutex<Waiting>,
}

impl std::fmt::Debug for SoundBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SoundBuffer").finish_non_exhaustive()
    }
}

impl Default for SoundBuffer {
    fn default() -> Self {
        Self {
            waiting: Mutex::new(Waiting {
                sound: VecDeque::with_capacity(ROOM),
                between: 0.0,
                collecting: true,
                ends_silent: true,
                needed: LEAST_WAITING,
                taken: 0,
                average: 0.0,
                since_gap: 0,
                hopeless_gaps: 0,
            }),
        }
    }
}

impl SoundBuffer {
    /// Puts in what came from the other device, in the format of [`cdrp_domain::sound`].
    pub fn push(&self, samples: &[i16]) {
        let (moments, _) = samples.as_chunks::<CHANNELS>();
        if moments.is_empty() {
            return;
        }
        // Before the lock, so that a player waits as little as possible.
        let is_silent = moments.iter().flatten().all(|sample| *sample == 0);
        self.lock().push(moments, is_silent);
    }

    /// Fills `out` with what to play next: sound, or silence if there is none. Waits at most while
    /// one packet is put in, so a player may call it on the thread of the sound card.
    pub fn fill(&self, out: &mut [i16]) {
        self.lock().fill(out);
    }

    /// The sound comes too late again and again, although as much waits as may.
    pub fn is_hopeless(&self) -> bool {
        self.lock().hopeless_gaps >= HOPELESS
    }

    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

struct Waiting {
    /// The first one was played already: the sound after it needs it.
    sound: VecDeque<Moment>,
    /// How far the player is from the second moment to the third one, from 0 to 1.
    between: f64,
    /// Nothing is played until enough waits.
    collecting: bool,
    /// The last sound that came was silence, so nothing is missing after it.
    ends_silent: bool,
    /// How many moments should wait on this network.
    needed: usize,
    /// How many moments the player takes at once.
    taken: usize,
    /// How many did, on average.
    average: f64,
    /// Moments played since the sound came too late.
    since_gap: usize,
    /// How often that happened although the most waited, each time soon after the time before.
    hopeless_gaps: usize,
}

impl Waiting {
    fn push(&mut self, moments: &[Moment], is_silent: bool) {
        self.sound.extend(moments);
        self.ends_silent = is_silent;
        if self.sound.len() > self.wanted() + TOO_MUCH {
            self.leave_out_late_sound();
        }
    }

    fn fill(&mut self, out: &mut [i16]) {
        let (out, _) = out.as_chunks_mut::<CHANNELS>();
        self.taken = out.len();
        let wanted = self.wanted();
        if self.collecting && self.sound.len() >= wanted {
            self.collecting = false;
            self.leave_out_late_sound();
            self.average = self.sound.len() as f64;
        }
        if self.collecting {
            out.fill([0; CHANNELS]);
            return;
        }
        let share = (out.len() as f64 / AVERAGE_TIME).min(1.0);
        self.average += (self.sound.len() as f64 - self.average) * share;
        let too_many = self.average - wanted as f64;
        let faster = (too_many / CORRECTION_TIME).clamp(-MOST_CORRECTION, MOST_CORRECTION);

        let mut ran_out = false;
        for moment in out.iter_mut() {
            let next = if ran_out {
                None
            } else {
                self.next(1.0 + faster)
            };
            ran_out = next.is_none();
            *moment = next.unwrap_or_default();
        }
        if ran_out {
            self.start_again();
        } else {
            self.count_quiet_time(out.len());
        }
    }

    fn next(&mut self, step: f64) -> Option<Moment> {
        let mut first = self.sound.iter().copied();
        let neighbours = [first.next()?, first.next()?, first.next()?, first.next()?];
        let moment = between(neighbours, self.between);
        self.between += step;
        while self.between >= 1.0 {
            self.sound.pop_front();
            self.between -= 1.0;
        }
        Some(moment)
    }

    /// How many moments should wait. A player that takes much at once needs that much, and a packet
    /// that is on its way.
    fn wanted(&self) -> usize {
        self.needed.max(self.taken + PACKET_SAMPLES / CHANNELS)
    }

    fn leave_out_late_sound(&mut self) {
        let late = self.sound.len().saturating_sub(self.wanted());
        self.sound.drain(..late);
    }

    fn start_again(&mut self) {
        self.sound.clear();
        self.between = 0.0;
        self.collecting = true;
        if !self.ends_silent {
            self.count_gap();
        }
        self.since_gap = 0;
    }

    fn count_gap(&mut self) {
        if self.since_gap >= SOON {
            self.hopeless_gaps = 0;
        }
        if self.needed == MOST_WAITING {
            self.hopeless_gaps += 1;
        }
        self.needed = (self.needed + MORE_AFTER_A_GAP).min(MOST_WAITING);
    }

    fn count_quiet_time(&mut self, played: usize) {
        self.since_gap += played;
        if self.since_gap >= QUIET_TIME {
            self.since_gap = 0;
            self.hopeless_gaps = 0;
            self.needed = (self.needed - LESS_AFTER_QUIET).max(LEAST_WAITING);
        }
    }
}

/// The sound between the second and the third of four neighbours. `at` goes from 0 to 1.
fn between(neighbours: [Moment; 4], at: f64) -> Moment {
    let [before, from, to, after] = neighbours;
    [
        curve([before[0], from[0], to[0], after[0]], at),
        curve([before[1], from[1], to[1], after[1]], at),
    ]
}

/// A smooth curve through four samples (Catmull-Rom).
fn curve(samples: [i16; 4], at: f64) -> i16 {
    let [before, from, to, after] = samples.map(f64::from);
    let bend = 2.0 * before - 5.0 * from + 4.0 * to - after;
    let twist = 3.0 * (from - to) + after - before;
    let sample = from + 0.5 * at * (to - before + at * (bend + at * twist));
    // `as` keeps what is too loud at the largest value.
    sample.round() as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    const TONE: f64 = 440.0;
    const LOUD: f64 = 10_000.0;
    const PACKET: usize = PACKET_SAMPLES / CHANNELS;

    /// The device that sends, the network and the player, in pretended time.
    struct Rig {
        buffer: SoundBuffer,
        /// Moments that the other device recorded so far.
        recorded: usize,
        /// Recorded, but still on the way.
        on_the_way: Vec<i16>,
        played: Vec<i16>,
    }

    impl Rig {
        fn new() -> Self {
            Self {
                buffer: SoundBuffer::default(),
                recorded: 0,
                on_the_way: Vec::new(),
                played: Vec::new(),
            }
        }

        fn record(&mut self, moments: usize) {
            for _ in 0..moments {
                let time = self.recorded as f64 / f64::from(SAMPLE_RATE);
                let sample = (std::f64::consts::TAU * TONE * time).sin() * LOUD;
                self.on_the_way.extend([sample.round() as i16; CHANNELS]);
                self.recorded += 1;
            }
        }

        fn arrive(&mut self) {
            let sound = std::mem::take(&mut self.on_the_way);
            for packet in sound.chunks(PACKET_SAMPLES) {
                self.buffer.push(packet);
            }
        }

        fn play(&mut self, moments: usize) {
            let mut out = vec![0; moments * CHANNELS];
            self.buffer.fill(&mut out);
            self.played.extend(out);
        }

        /// Everything goes well for so long.
        fn run(&mut self, milliseconds: usize) {
            for _ in 0..milliseconds / 10 {
                self.record(PACKET);
                self.arrive();
                self.play(PACKET);
            }
        }

        fn waiting(&self) -> usize {
            self.buffer.lock().sound.len()
        }

        /// Moments of silence after the sound began.
        fn gaps(&self) -> usize {
            let (moments, _) = self.played.as_chunks::<CHANNELS>();
            let silent = |moment: &&Moment| moment.iter().all(|sample| *sample == 0);
            let started = moments.iter().skip_while(silent);
            let mut in_a_row = 0;
            let mut gaps = 0;
            for moment in started {
                in_a_row = if silent(&moment) { in_a_row + 1 } else { 0 };
                // A tone goes through zero for one moment.
                gaps += usize::from(in_a_row > 2);
            }
            gaps
        }

        /// The largest step from one moment to the next. A cut in the tone makes a large one.
        fn largest_step(&self) -> i32 {
            let (moments, _) = self.played.as_chunks::<CHANNELS>();
            let steps = moments.windows(2).map(|two| {
                let [before, after] = [two[0][0], two[1][0]].map(i32::from);
                (after - before).abs()
            });
            steps.max().unwrap_or(0)
        }
    }

    /// The largest step of the tone itself, and a little for rounding.
    fn step_of_the_tone() -> i32 {
        (std::f64::consts::TAU * TONE / f64::from(SAMPLE_RATE) * LOUD * 1.02) as i32
    }

    #[test]
    fn a_good_network_gives_the_same_tone_after_a_short_wait() {
        let mut rig = Rig::new();
        rig.run(10_000);
        assert_eq!(rig.gaps(), 0);
        assert!(rig.largest_step() <= step_of_the_tone());
        let silent_first = rig.played.iter().take_while(|it| **it == 0).count() / CHANNELS;
        assert!((moments(40)..=moments(70)).contains(&silent_first));
        assert!(rig.waiting() <= moments(70));
    }

    #[test]
    fn different_clocks_give_no_gap_and_no_longer_delay() {
        // As much in two minutes as real clocks, which differ ten times less, in twenty.
        for clock_difference in [-0.002, 0.002] {
            let mut rig = Rig::new();
            rig.run(1000);
            let mut due = 0.0;
            for _ in 0..2 * 60 * 100 {
                due += PACKET as f64 * (1.0 + clock_difference);
                rig.record(due as usize);
                due -= (due as usize) as f64;
                rig.arrive();
                rig.play(PACKET);
            }
            assert_eq!(rig.gaps(), 0);
            assert!(rig.largest_step() <= step_of_the_tone());
            let waiting = rig.waiting();
            assert!((moments(25)..=moments(75)).contains(&waiting), "{waiting}");
        }
    }

    #[test]
    fn small_delays_are_not_heard() {
        let mut rig = Rig::new();
        rig.run(1000);
        for _ in 0..100 {
            // Nothing arrives for 40 ms, then everything at once.
            for _ in 0..4 {
                rig.record(PACKET);
                rig.play(PACKET);
            }
            rig.arrive();
            rig.run(60);
        }
        assert_eq!(rig.gaps(), 0);
        assert!(rig.largest_step() <= step_of_the_tone());
    }

    #[test]
    fn after_a_stall_the_late_sound_is_left_out() {
        let mut rig = Rig::new();
        rig.run(1000);
        for _ in 0..300 {
            rig.record(PACKET);
            rig.play(PACKET);
        }
        rig.arrive();
        rig.run(100);
        assert!(rig.waiting() <= moments(100), "{}", rig.waiting());
        rig.played.clear();
        rig.run(1000);
        assert_eq!(rig.gaps(), 0);
    }

    #[test]
    fn a_network_that_is_often_late_gets_a_longer_wait() {
        let mut rig = Rig::new();
        let stutter = |rig: &mut Rig, times: usize| {
            for _ in 0..times {
                for _ in 0..10 {
                    rig.record(PACKET);
                    rig.play(PACKET);
                }
                rig.arrive();
                rig.run(200);
            }
        };
        rig.run(1000);
        stutter(&mut rig, 20);
        rig.played.clear();
        stutter(&mut rig, 20);
        assert_eq!(rig.gaps(), 0);
        assert!(rig.waiting() <= MOST_WAITING + TOO_MUCH);

        let needed = rig.buffer.lock().needed;
        rig.run(65_000);
        assert_eq!(
            rig.buffer.lock().needed,
            needed - 2 * LESS_AFTER_QUIET,
            "slowly shorter again on a good network"
        );
    }

    #[test]
    fn a_network_that_is_too_slow_is_noticed() {
        let seconds_until_hopeless = |percent: usize| {
            let mut rig = Rig::new();
            (1..=60).find(|_| {
                for _ in 0..100 {
                    rig.record(PACKET * percent / 100);
                    rig.arrive();
                    rig.play(PACKET);
                }
                rig.buffer.is_hopeless()
            })
        };
        assert!(seconds_until_hopeless(50).unwrap() <= 6);
        assert!(seconds_until_hopeless(85).unwrap() <= 15);
        assert_eq!(seconds_until_hopeless(100), None);
    }

    #[test]
    fn a_stall_now_and_then_is_not_hopeless() {
        let mut rig = Rig::new();
        for _ in 0..20 {
            for _ in 0..50 {
                rig.record(PACKET);
                rig.play(PACKET);
            }
            rig.arrive();
            rig.run(6000);
            assert!(!rig.buffer.is_hopeless());
        }
    }

    #[test]
    fn the_end_of_a_sound_is_no_gap() {
        let mut rig = Rig::new();
        rig.run(500);
        rig.buffer.push(&[0; PACKET_SAMPLES * 10]);
        for _ in 0..100 {
            rig.play(PACKET);
        }
        assert_eq!(rig.buffer.lock().needed, LEAST_WAITING);
        rig.played.clear();
        rig.run(500);
        assert_eq!(rig.gaps(), 0);
    }

    #[test]
    fn a_player_that_takes_much_at_once_gets_no_gaps() {
        let mut rig = Rig::new();
        for _ in 0..200 {
            for _ in 0..10 {
                rig.record(PACKET);
                rig.arrive();
            }
            rig.play(PACKET * 10);
        }
        assert_eq!(rig.gaps(), 0);
    }

    #[test]
    fn loud_sound_does_not_turn_over() {
        let peak = [i16::MIN, i16::MAX, i16::MAX, i16::MIN];
        assert_eq!(curve(peak, 0.5), i16::MAX);
        assert_eq!(curve(peak, 0.0), i16::MAX);
    }
}
