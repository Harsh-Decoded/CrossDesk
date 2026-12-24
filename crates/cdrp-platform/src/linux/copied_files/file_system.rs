//! Shows the files of another device as a read-only file system (FUSE).
//!
//! Names, sizes and times come from the list, at once. Contents are fetched when a program reads
//! them, away from the thread that talks to the kernel, so a slow file holds up nothing else.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cdrp_application::CancellationToken;
use cdrp_application::copied_files::OpenFile;
use cdrp_application::ports::{CopiedFileError, CopiedFiles};
use cdrp_domain::copied_files::EntryKind;
use fuser::{
    AccessFlags, Errno, FileAttr, FileHandle, FileType, Filesystem, FopenFlags, Generation,
    INodeNo, LockOwner, OpenFlags, ReplyAttr, ReplyData, ReplyDirectory, ReplyEmpty, ReplyEntry,
    ReplyLseek, ReplyOpen, ReplyStatx, ReplyXattr, Request, StatxMask,
};
use tokio::runtime::Handle;

use super::reads::{Read, ReadQueue};
use super::tree::{Node, Tree, place_of};

/// How long the kernel may remember names and sizes. The list never changes.
const REMEMBERED: Duration = Duration::from_secs(24 * 60 * 60);

/// What programs may do with the files. File managers give the pasted files the same rights.
const FILE_RIGHTS: u16 = 0o644;
const FOLDER_RIGHTS: u16 = 0o755;

const BLOCK_SIZE: u32 = 4096;
/// `stat` counts in these, whatever the block size is.
const STAT_BLOCK: u64 = 512;

/// The user and the group that the files belong to.
#[derive(Clone, Copy)]
pub(super) struct Owner {
    pub user: u32,
    pub group: u32,
}

pub(super) struct CopiedFileSystem {
    /// Gone as soon as the files are not on offer any more, also while a program still looks at
    /// the folder.
    files: Weak<dyn CopiedFiles>,
    tree: Tree,
    owner: Owner,
    /// For entries without a time of their own.
    offered: SystemTime,
    stopped: CancellationToken,
    runtime: Handle,
    open_files: Mutex<HashMap<u64, ReadQueue>>,
    next_handle: AtomicU64,
}

impl CopiedFileSystem {
    /// `stopped` ends all reads, those that wait and those that come later.
    pub fn new(
        files: &Arc<dyn CopiedFiles>,
        owner: Owner,
        stopped: CancellationToken,
        runtime: Handle,
    ) -> Self {
        Self {
            files: Arc::downgrade(files),
            tree: Tree::new(files.list()),
            owner,
            offered: SystemTime::now(),
            stopped,
            runtime,
            open_files: Mutex::default(),
            next_handle: AtomicU64::new(1),
        }
    }

    fn attributes(&self, number: u64, node: &Node) -> FileAttr {
        let (kind, rights, size, links) = match node.kind {
            EntryKind::Folder => (FileType::Directory, FOLDER_RIGHTS, 0, 2),
            EntryKind::File { size } => (FileType::RegularFile, FILE_RIGHTS, size, 1),
        };
        let modified = node.modified.map(Duration::from_secs);
        let modified = modified.and_then(|time| UNIX_EPOCH.checked_add(time));
        let time = modified.unwrap_or(self.offered);
        FileAttr {
            ino: INodeNo(number),
            size,
            blocks: size.div_ceil(STAT_BLOCK),
            atime: time,
            mtime: time,
            ctime: time,
            crtime: time,
            kind,
            perm: rights,
            nlink: links,
            uid: self.owner.user,
            gid: self.owner.group,
            rdev: 0,
            blksize: BLOCK_SIZE,
            flags: 0,
        }
    }

    fn file(&self, number: u64) -> Option<OpenFile> {
        OpenFile::new(self.files.upgrade()?, place_of(number)?)
    }

    fn open_files(&self) -> MutexGuard<'_, HashMap<u64, ReadQueue>> {
        let open_files = self.open_files.lock();
        open_files.unwrap_or_else(PoisonError::into_inner)
    }
}

impl Filesystem for CopiedFileSystem {
    fn lookup(&self, _: &Request, folder: INodeNo, name: &OsStr, reply: ReplyEntry) {
        let number = self.tree.node(folder.0).and_then(|node| node.child(name));
        let found = number.and_then(|number| Some((number, self.tree.node(number)?)));
        match found {
            Some((number, node)) => {
                let attributes = self.attributes(number, node);
                reply.entry(&REMEMBERED, &attributes, Generation(0));
            }
            None => reply.error(Errno::ENOENT),
        }
    }

    fn getattr(&self, _: &Request, number: INodeNo, _: Option<FileHandle>, reply: ReplyAttr) {
        match self.tree.node(number.0) {
            Some(node) => reply.attr(&REMEMBERED, &self.attributes(number.0, node)),
            None => reply.error(Errno::ENOENT),
        }
    }

    fn readdir(
        &self,
        _: &Request,
        number: INodeNo,
        _: FileHandle,
        already_read: u64,
        mut reply: ReplyDirectory,
    ) {
        let Some(node) = self.tree.node(number.0) else {
            return reply.error(Errno::ENOENT);
        };
        let every_folder_has = [(".", number.0), ("..", node.folder)];
        let entries = every_folder_has.into_iter().chain(node.children());
        let already_read = usize::try_from(already_read).unwrap_or(usize::MAX);
        for ((name, number), next) in entries.zip(1..).skip(already_read) {
            let kind = match self.tree.node(number).map(|node| node.kind) {
                Some(EntryKind::File { .. }) => FileType::RegularFile,
                _ => FileType::Directory,
            };
            let is_full = reply.add(INodeNo(number), next, kind, name);
            if is_full {
                break;
            }
        }
        reply.ok();
    }

    fn open(&self, _: &Request, number: INodeNo, _: OpenFlags, _: bool, reply: ReplyOpen) {
        let Some(file) = self.file(number.0) else {
            return reply.error(Errno::EIO);
        };
        let handle = self.next_handle.fetch_add(1, Ordering::Relaxed);
        if file.size() == 0 {
            let opening = open_empty_file(file, FileHandle(handle), self.stopped.clone(), reply);
            self.runtime.spawn(opening);
            return;
        }
        let queue = ReadQueue::new(file, self.stopped.clone(), &self.runtime);
        self.open_files().insert(handle, queue);
        reply.opened(FileHandle(handle), FopenFlags::empty());
    }

    fn read(
        &self,
        _: &Request,
        _: INodeNo,
        handle: FileHandle,
        start: u64,
        length: u32,
        _: OpenFlags,
        _: Option<LockOwner>,
        reply: ReplyData,
    ) {
        let open_files = self.open_files();
        let Some(queue) = open_files.get(&handle.0) else {
            return reply.error(Errno::EBADF);
        };
        queue.push(Read {
            start,
            length: length as usize,
            answer: Box::new(|bytes| match bytes {
                Ok(bytes) => reply.data(&bytes),
                // Never fewer bytes: a file manager would take that for the end of the file.
                Err(error) => {
                    tracing::debug!(%error, "a pasted file cannot be read");
                    reply.error(Errno::EIO);
                }
            }),
        });
    }

    fn release(
        &self,
        _: &Request,
        _: INodeNo,
        handle: FileHandle,
        _: OpenFlags,
        _: Option<LockOwner>,
        _: bool,
        reply: ReplyEmpty,
    ) {
        self.open_files().remove(&handle.0);
        reply.ok();
    }

    /// Everybody whom the kernel lets in may read everything, and it lets nobody write.
    fn access(&self, _: &Request, _: INodeNo, _: AccessFlags, reply: ReplyEmpty) {
        reply.ok();
    }

    // The rest says no. The kernel does without it and never asks again, but `fuser` would write a
    // warning into the log for each of them.

    fn flush(&self, _: &Request, _: INodeNo, _: FileHandle, _: LockOwner, reply: ReplyEmpty) {
        reply.error(Errno::ENOSYS);
    }

    fn statx(
        &self,
        _: &Request,
        _: INodeNo,
        _: Option<FileHandle>,
        _: u32,
        _: StatxMask,
        reply: ReplyStatx,
    ) {
        reply.error(Errno::ENOSYS);
    }

    fn lseek(&self, _: &Request, _: INodeNo, _: FileHandle, _: i64, _: i32, reply: ReplyLseek) {
        reply.error(Errno::ENOSYS);
    }

    fn getxattr(&self, _: &Request, _: INodeNo, _: &OsStr, _: u32, reply: ReplyXattr) {
        reply.error(Errno::ENOSYS);
    }

    fn listxattr(&self, _: &Request, _: INodeNo, _: u32, reply: ReplyXattr) {
        reply.error(Errno::ENOSYS);
    }
}

/// The kernel reads nothing from an empty file. So this is the only chance to find out whether the
/// file is still empty on the other device.
async fn open_empty_file(
    mut file: OpenFile,
    handle: FileHandle,
    stopped: CancellationToken,
    reply: ReplyOpen,
) {
    let nothing = stopped.run_until_cancelled(file.read(0, 0)).await;
    match nothing.unwrap_or(Err(CopiedFileError::Stopped)) {
        Ok(_) => reply.opened(handle, FopenFlags::empty()),
        Err(error) => {
            tracing::debug!(%error, "a pasted file that was empty cannot be opened");
            reply.error(Errno::EIO);
        }
    }
}

/// Shows that this computer can show files. The desktop looks into every new mount at once, so it
/// needs answers.
pub(super) struct NoFiles;

impl Filesystem for NoFiles {
    fn lookup(&self, _: &Request, _: INodeNo, _: &OsStr, reply: ReplyEntry) {
        reply.error(Errno::ENOENT);
    }

    fn getattr(&self, _: &Request, _: INodeNo, _: Option<FileHandle>, reply: ReplyAttr) {
        reply.error(Errno::ENOENT);
    }

    fn access(&self, _: &Request, _: INodeNo, _: AccessFlags, reply: ReplyEmpty) {
        reply.error(Errno::ENOENT);
    }
}
