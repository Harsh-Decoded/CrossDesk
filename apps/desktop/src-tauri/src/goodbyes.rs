//! Knows when every other device has heard that its session is over. An app that ends must wait for
//! that: the others would take the silence for a broken network, and wait for half a minute.

use std::sync::{Mutex, PoisonError, mpsc};
use std::time::Duration;

/// The core itself stops waiting for an answer after a second, and then sends its last packets.
const LONGEST_GOODBYE: Duration = Duration::from_millis(1500);

/// Kept by a session until the other device knows that it is over. Nothing is ever sent with it:
/// [`Goodbyes`] sees when the last one is gone.
pub type Goodbye = mpsc::Sender<()>;

#[derive(Debug)]
pub struct Goodbyes {
    /// Copied for each session. Gone as soon as no session may start any more.
    one: Mutex<Option<Goodbye>>,
    all_said: Mutex<mpsc::Receiver<()>>,
}

impl Default for Goodbyes {
    fn default() -> Self {
        let (one, all_said) = mpsc::channel();
        Self {
            one: Mutex::new(Some(one)),
            all_said: Mutex::new(all_said),
        }
    }
}

impl Goodbyes {
    /// For a new session, or `None` when the app ends.
    pub fn one_more(&self) -> Option<Goodbye> {
        self.one
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn no_more(&self) {
        *self.one.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Returns when all are said, or when somebody took too long to answer.
    pub fn wait(&self) {
        let all_said = self.all_said.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = all_said.recv_timeout(LONGEST_GOODBYE);
    }
}
