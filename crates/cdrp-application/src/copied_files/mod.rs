//! Files that somebody copies on one device and pastes on the other.
//!
//! When something is copied, only a list of names and sizes goes to the other side. The contents
//! are fetched there while somebody pastes.

mod give;
mod open_file;
mod paste;
mod remote;
mod save;
mod take;

use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::Duration;

use cdrp_domain::SessionId;
use cdrp_domain::copied_files::NameRules;
use cdrp_domain::transfer::TransferDirection;
use cdrp_protocol::pb;
use cdrp_protocol::pb::control_message::Body;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

pub use open_file::OpenFile;
pub use save::{SaveError, Saved, save};

pub(crate) use self::give::{FilesHere, Giver, LocalCopies};
pub(crate) use self::paste::Pasted;
pub(crate) use self::take::{ReceivedList, Taker};

use self::give::GiverParts;
use self::paste::{FileSession, NotGivenFn};
use crate::ports::{CopiedFilesPorts, PasteProblem, PeerConnection};
use crate::sharing::Sharing;
use crate::transfer::{RunningTransfers, UpdateFn};

/// After this long without a word from the other side, a file cannot be read. A file manager must
/// not wait longer.
const SILENCE: Duration = Duration::from_secs(30);
/// More would leave less room for the picture and the mouse.
const FILES_AT_ONCE: usize = 2;

/// What this device tells the other one about itself.
pub(crate) const fn support(ports: Option<&CopiedFilesPorts>) -> pb::CopiedFilesSupport {
    let can = ports.is_some();
    pb::CopiedFilesSupport {
        gives: can,
        takes: can,
    }
}

const fn not_given_to_wire(why: PasteProblem) -> pb::NotGiven {
    match why {
        PasteProblem::TooMany => pb::NotGiven::TooMany,
        PasteProblem::PathTooLong => pb::NotGiven::PathTooLong,
        PasteProblem::Unreadable => pb::NotGiven::Unreadable,
        // Nobody on the other side has to know about the others.
        _ => pb::NotGiven::Unspecified,
    }
}

const fn not_given_from_wire(why: pb::NotGiven) -> Option<PasteProblem> {
    match why {
        pb::NotGiven::Unspecified => None,
        pb::NotGiven::TooMany => Some(PasteProblem::TooMany),
        pb::NotGiven::PathTooLong => Some(PasteProblem::PathTooLong),
        pb::NotGiven::Unreadable => Some(PasteProblem::Unreadable),
    }
}

/// Everything it takes to copy and paste files in one session.
pub(crate) struct FileSetup {
    pub ports: CopiedFilesPorts,
    /// What the other device told about itself.
    pub there: pb::CopiedFilesSupport,
    /// For the names on the other device.
    pub rules_there: NameRules,
    /// Whether this device is the one that is controlled.
    pub is_host: bool,
    pub connection: Arc<dyn PeerConnection>,
    pub session_id: SessionId,
    pub over: CancellationToken,
    pub running: Arc<RunningTransfers>,
    pub on_update: UpdateFn,
    pub on_pasted: Arc<dyn Fn(Pasted) + Send + Sync>,
    pub on_not_given: NotGivenFn,
    pub control: mpsc::Sender<Body>,
    /// Work that has to end before the session is really over.
    pub tasks: TaskTracker,
}

impl FileSetup {
    pub(crate) fn start(
        self,
        sharing: Sharing,
        copies: Arc<AtomicU64>,
    ) -> (Option<Arc<Giver>>, Option<Arc<Taker>>) {
        let (gives, takes) = if self.is_host {
            (TransferDirection::Download, TransferDirection::Upload)
        } else {
            (TransferDirection::Upload, TransferDirection::Download)
        };
        let session = FileSession {
            id: self.session_id,
            sharing,
            over: self.over,
            running: self.running,
            on_update: self.on_update,
            on_pasted: self.on_pasted,
            on_not_given: self.on_not_given,
            control: self.control,
            tasks: self.tasks,
        };
        let taker = self.there.gives.then(|| {
            let clipboard = Arc::clone(&self.ports.clipboard);
            let connection = Arc::clone(&self.connection);
            Arc::new(Taker::new(connection, clipboard, session.clone(), takes))
        });
        let giver = self.there.takes.then(|| {
            // At the host, the visitor is there all the time.
            let in_use = self.is_host;
            Arc::new(Giver::new(GiverParts {
                connection: self.connection,
                ports: self.ports,
                session,
                direction: gives,
                rules_there: self.rules_there,
                in_use,
                copies,
            }))
        });
        (giver, taker)
    }
}
