//! The door of this device: others can come in while it is open. Closing it takes a moment,
//! because everybody who is connected is told first. Only an app that quits waits for that.

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use cdrp_application::CancellationToken;
use cdrp_application::host::HostService;
use cdrp_presentation::Notice;
use cdrp_transport::QuicListener;
use tokio::runtime::Handle;

/// The core itself stops waiting after little more than a second, and then sends its last packets.
const LONGEST_GOODBYE: Duration = Duration::from_millis(1500);
/// The last goodbye, and the moment until the system gives the port back.
const PORT_RELEASE_TIME: Duration = Duration::from_secs(3);

#[derive(Debug, Default)]
pub(crate) struct Door {
    open: Option<OpenDoor>,
    closed: Vec<ClosedDoor>,
    /// Why nobody can come in, although that was chosen.
    pub problem: Option<Notice>,
}

#[derive(Debug)]
struct OpenDoor {
    closing: CancellationToken,
    everybody_left: EverybodyLeft,
}

/// One where the last people may still be told that it is over.
#[derive(Debug)]
pub(crate) struct ClosedDoor {
    since: Instant,
    everybody_left: EverybodyLeft,
}

/// Nothing is ever sent here: the sender goes away when everybody left.
type EverybodyLeft = mpsc::Receiver<()>;

impl Door {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Lets people in through `listener`, and nobody through the door that was open before.
    pub fn open(&mut self, listener: QuicListener, host: HostService, runtime: &Handle) {
        self.close();
        let closing = CancellationToken::new();
        let (somebody_there, everybody_left) = mpsc::channel();
        self.open = Some(OpenDoor {
            closing: closing.clone(),
            everybody_left,
        });
        self.problem = None;
        runtime.spawn(async move {
            host.serve_until(Arc::new(listener), closing).await;
            drop(somebody_there);
        });
    }

    /// Nobody gets in from now on. Returns whether it was open.
    pub fn close(&mut self) -> bool {
        let Some(door) = self.open.take() else {
            return false;
        };
        door.closing.cancel();
        self.closed.retain(ClosedDoor::may_hold_its_port);
        self.closed.push(ClosedDoor {
            since: Instant::now(),
            everybody_left: door.everybody_left,
        });
        true
    }

    /// Whether a port that is taken may be one that this app gave up just now.
    pub fn may_hold_a_port(&self) -> bool {
        self.closed.iter().any(ClosedDoor::may_hold_its_port)
    }

    pub fn take_closed(&mut self) -> Vec<ClosedDoor> {
        std::mem::take(&mut self.closed)
    }
}

impl ClosedDoor {
    fn may_hold_its_port(&self) -> bool {
        self.since.elapsed() < PORT_RELEASE_TIME
    }

    /// Waits until everybody who was there knows that it is over. That is quick, and has an end
    /// also when somebody does not answer.
    pub fn wait_until_empty(self) {
        let left = LONGEST_GOODBYE.saturating_sub(self.since.elapsed());
        let _ = self.everybody_left.recv_timeout(left);
    }
}
