//! The sound that a host plays, on its way to the viewers.
//!
//! There is one format: 48 000 times a second one sample for the left and one for the right ear.
//! Whoever records or plays on a device converts from and to it.

/// Samples per second, for each ear.
pub const SAMPLE_RATE: u32 = 48_000;
/// Left and right.
pub const CHANNELS: usize = 2;
/// Samples in one packet, both ears counted: 10 ms.
pub const PACKET_SAMPLES: usize = SAMPLE_RATE as usize / 100 * CHANNELS;

/// Why a viewer that may hear the host gets no sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SoundProblem {
    /// The host has no loudspeakers and no headphones.
    NoOutput,
    /// The host hears the viewer at the same time. Both together would go round in circles.
    OtherDirection,
    /// The host cannot record what it plays.
    NotRecorded,
    /// Less than the sound needs comes through, so the viewer does without it for a while.
    SlowNetwork,
}
