//! Takes over what was copied on the other device, so that it can be pasted here.

use std::sync::{Arc, Mutex, Weak};

use cdrp_domain::copied_files::{BadList, CopiedEntry, CopiedList, MAX_COPIED_ENTRIES, NameRules};
use cdrp_domain::transfer::TransferDirection;
use cdrp_protocol::convert::copied_entry_from_wire;
use cdrp_protocol::{StreamKind, pb, read_message};
use tokio::sync::Semaphore;

use super::paste::{FileSession, OpenList};
use super::remote::{RemoteFiles, Source};
use super::{FILES_AT_ONCE, SILENCE, not_given_from_wire};
use crate::ports::{ByteReceiver, FileClipboardPort, OfferedFiles, PasteProblem, PeerConnection};

const MAX_BYTES: usize = StreamKind::CopiedFileList.max_message_bytes();

/// A list as the other side sent it.
pub(crate) struct ReceivedList {
    pub copy: u64,
    /// `None`: what was copied before cannot be pasted any more, and there is nothing new.
    pub list: Option<CopiedList>,
    /// Why there is nothing new, if the person here has to know.
    pub not_given: Option<PasteProblem>,
    /// The files of the list before, once more.
    pub again: bool,
}

pub(crate) struct Taker {
    connection: Arc<dyn PeerConnection>,
    clipboard: Arc<dyn FileClipboardPort>,
    session: FileSession,
    direction: TransferDirection,
    slots: Arc<Semaphore>,
    /// The newest one, and older ones with a paste that is still running.
    lists: Mutex<Vec<OpenList>>,
    /// The files that were put on the clipboard here last.
    last_offer: Mutex<Option<Weak<dyn OfferedFiles>>>,
}

impl Taker {
    pub(crate) fn new(
        connection: Arc<dyn PeerConnection>,
        clipboard: Arc<dyn FileClipboardPort>,
        session: FileSession,
        direction: TransferDirection,
    ) -> Self {
        Self {
            connection,
            clipboard,
            session,
            direction,
            slots: Arc::new(Semaphore::new(FILES_AT_ONCE)),
            lists: Mutex::default(),
            last_offer: Mutex::default(),
        }
    }

    pub(crate) fn is_allowed(&self) -> bool {
        self.session.sharing.is_on()
    }

    /// Reads one list. `None` if it did not arrive completely, or is not allowed.
    pub(crate) async fn receive(&self, recv: ByteReceiver) -> Option<ReceivedList> {
        if !self.is_allowed() {
            return None;
        }
        tokio::select! {
            biased;
            _ = self.session.sharing.until_off() => None,
            received = receive_list(recv) => received,
        }
    }

    /// Puts a list on the clipboard of this device, instead of what came before. Returns whether
    /// there are files on the clipboard now.
    pub(crate) async fn offer(&self, received: ReceivedList) -> bool {
        // Somebody can have copied something else here, and wants to paste that.
        let is_wanted = !received.again || self.is_on_clipboard().await;
        self.replace();
        if let Some(why) = received.not_given {
            (self.session.on_not_given)(why);
        }
        if !is_wanted {
            return false;
        }
        let Some(list) = received.list else {
            return false;
        };
        let list = list.with_names_for(NameRules::here());
        let open = OpenList::new(&self.session, received.copy, &list, self.direction, None);
        let files = Arc::new(RemoteFiles {
            list,
            source: Source {
                connection: Arc::clone(&self.connection),
                open: open.clone(),
                slots: Arc::clone(&self.slots),
            },
        });
        self.lists_now(|lists| lists.push(open.clone()));
        let clipboard = Arc::clone(&self.clipboard);
        let offered = tokio::task::spawn_blocking(move || clipboard.offer(files)).await;
        match offered {
            Ok(Ok(offered)) => {
                let offered: Arc<dyn OfferedFiles> = Arc::from(offered);
                if let Ok(mut last) = self.last_offer.lock() {
                    *last = Some(Arc::downgrade(&offered));
                }
                open.offered(offered);
                return true;
            }
            Ok(Err(error)) => tracing::warn!(%error, "files cannot be put on the clipboard"),
            Err(error) => tracing::warn!(%error, "files cannot be put on the clipboard"),
        }
        open.replace();
        false
    }

    /// Whether the files that were offered last are still on the clipboard here.
    async fn is_on_clipboard(&self) -> bool {
        let last = self.last_offer.lock().ok().and_then(|last| last.clone());
        let Some(offered) = last.and_then(|last| last.upgrade()) else {
            return false;
        };
        let asked = tokio::task::spawn_blocking(move || offered.is_on_clipboard()).await;
        asked.unwrap_or(false)
    }

    /// Something newer is on the clipboard. Whatever is being pasted goes on.
    pub(crate) fn replace(&self) {
        self.lists_now(|lists| lists.iter().for_each(OpenList::replace));
    }

    /// Somebody pressed Cancel on the other side.
    pub(crate) fn stop(&self, copy: u64) {
        self.lists_now(|lists| {
            let list = lists.iter().find(|list| list.copy() == copy);
            list.inspect(|list| list.stop_from_there());
        });
    }

    fn lists_now(&self, act: impl FnOnce(&mut Vec<OpenList>)) {
        if let Ok(mut lists) = self.lists.lock() {
            lists.retain(|list| !list.is_over());
            act(&mut lists);
        }
    }
}

async fn receive_list(mut recv: ByteReceiver) -> Option<ReceivedList> {
    let mut entries: Vec<CopiedEntry> = Vec::new();
    loop {
        let reading = read_message::<_, pb::CopiedFileList>(&mut recv, MAX_BYTES);
        let part = tokio::time::timeout(SILENCE, reading).await.ok()?.ok()??;
        let (copy, again, not_given) = (part.copy, part.again, part.not_given());
        if !part.last && part.entries.is_empty() {
            return None;
        }
        let added = add_to(&mut entries, part.entries);
        if added.is_ok() && !part.last {
            continue;
        }
        let list = added.and_then(|()| CopiedList::new(entries));
        let list = list
            .inspect_err(|error| tracing::warn!(%error, "the other side sent a bad list of files"));
        return Some(ReceivedList {
            copy,
            list: list.ok().filter(|list| !list.is_empty()),
            not_given: not_given_from_wire(not_given),
            again,
        });
    }
}

/// Checks every part of a list, so that a bad one cannot fill the memory before it ends.
fn add_to(entries: &mut Vec<CopiedEntry>, part: Vec<pb::CopiedEntry>) -> Result<(), BadList> {
    if entries.len() + part.len() > MAX_COPIED_ENTRIES {
        return Err(BadList::TooMany);
    }
    for entry in part {
        let entry = copied_entry_from_wire(entry);
        entry.check_name()?;
        entries.push(entry);
    }
    Ok(())
}
