//! What the host and the viewer do with sound, apart from recording and playing it.

mod buffer;
mod intake;
mod partners;

pub use buffer::SoundBuffer;
pub use intake::{SharedPacket, SoundIntake};
pub use partners::SoundPartners;
pub(crate) use partners::SoundTurn;
