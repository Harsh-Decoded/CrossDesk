//! Answers the reads of an open file one after the other.
//!
//! The kernel reads ahead: it asks for several pieces at once and need not keep their order. The
//! other device sends a file from its beginning to its end, so every jump would be a new start.

use cdrp_application::CancellationToken;
use cdrp_application::copied_files::OpenFile;
use cdrp_application::ports::CopiedFileError;
use tokio::runtime::Handle;
use tokio::sync::mpsc;

type Answer = Box<dyn FnOnce(Result<Vec<u8>, CopiedFileError>) + Send>;

/// A piece of the file that a program waits for.
pub(super) struct Read {
    pub start: u64,
    pub length: usize,
    pub answer: Answer,
}

/// Where the reads of one open file wait. Dropping it closes the file.
pub(super) struct ReadQueue(mpsc::UnboundedSender<Read>);

impl ReadQueue {
    pub fn new(file: OpenFile, stopped: CancellationToken, runtime: &Handle) -> Self {
        let (sender, reads) = mpsc::unbounded_channel();
        runtime.spawn(answer_all(file, reads, stopped));
        Self(sender)
    }

    pub fn push(&self, read: Read) {
        if let Err(mpsc::error::SendError(read)) = self.0.send(read) {
            (read.answer)(Err(CopiedFileError::Stopped));
        }
    }
}

/// Runs until the file is closed, or until the first error. The kernel asks again for a piece that
/// failed, and every try could take as long as the other device may be silent.
async fn answer_all(
    mut file: OpenFile,
    mut reads: mpsc::UnboundedReceiver<Read>,
    stopped: CancellationToken,
) {
    let mut waiting = Vec::new();
    let mut position = 0;
    let error = loop {
        while let Ok(read) = reads.try_recv() {
            waiting.push(read);
        }
        let Some(read) = take_next(&mut waiting, position) else {
            match reads.recv().await {
                Some(read) => waiting.push(read),
                None => return,
            }
            continue;
        };
        let bytes = stopped.run_until_cancelled(file.read(read.start, read.length));
        let bytes = bytes.await.unwrap_or(Err(CopiedFileError::Stopped));
        position = read.start.saturating_add(read.length as u64);
        let error = bytes.as_ref().err().copied();
        (read.answer)(bytes);
        if let Some(error) = error {
            break error;
        }
    };
    // The other device need not send on while the program still has the file open.
    drop(file);
    reads.close();
    while let Some(read) = reads.recv().await {
        waiting.push(read);
    }
    for read in waiting {
        (read.answer)(Err(error));
    }
}

/// The read that goes on at `position`, or the one that jumps least far ahead.
fn take_next(waiting: &mut Vec<Read>, position: u64) -> Option<Read> {
    let places = 0..waiting.len();
    let next = places.min_by_key(|place| {
        let start = waiting.get(*place).map_or(0, |read| read.start);
        (start < position, start)
    })?;
    Some(waiting.swap_remove(next))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tokio::sync::oneshot;

    use super::super::fake::{Content, FakeFiles, Trouble};
    use super::*;

    const PIECE: usize = 1000;

    fn queue(files: &Arc<FakeFiles>, stopped: &CancellationToken) -> ReadQueue {
        let file = OpenFile::new(files.clone(), 0).unwrap();
        ReadQueue::new(file, stopped.clone(), &Handle::current())
    }

    /// Asks for the pieces with these numbers, in this order.
    fn ask(
        queue: &ReadQueue,
        pieces: &[usize],
    ) -> Vec<oneshot::Receiver<Result<Vec<u8>, CopiedFileError>>> {
        let ask = |piece: &usize| {
            let (sender, answer) = oneshot::channel();
            queue.push(Read {
                start: (piece * PIECE) as u64,
                length: PIECE,
                answer: Box::new(|bytes| sender.send(bytes).unwrap()),
            });
            answer
        };
        pieces.iter().map(ask).collect()
    }

    fn content() -> Vec<u8> {
        (0..5 * PIECE).map(|place| (place / 7) as u8).collect()
    }

    #[tokio::test]
    async fn pieces_in_the_wrong_order_do_not_open_the_file_again() {
        let files = FakeFiles::one(Content::File(content()));
        let queue = queue(&files, &CancellationToken::new());
        let order = [1, 0, 4, 3, 2];
        for (piece, answer) in order.iter().zip(ask(&queue, &order)) {
            let expected = &content()[piece * PIECE..][..PIECE];
            assert_eq!(answer.await.unwrap().unwrap(), expected, "{piece}");
        }
        assert_eq!(files.opened(), [(0, 0)]);
    }

    #[tokio::test]
    async fn after_an_error_nothing_is_asked_again() {
        let files = FakeFiles::one(Content::Trouble(Trouble::ErrorAt(2 * PIECE), content()));
        let queue = queue(&files, &CancellationToken::new());
        let mut results = Vec::new();
        for answer in ask(&queue, &[0, 1, 2, 3]) {
            results.push(answer.await.unwrap().map(|bytes| bytes.len()));
        }
        let broken = Err(CopiedFileError::Changed);
        assert_eq!(results, [Ok(PIECE), Ok(PIECE), broken, broken]);
        for answer in ask(&queue, &[2]) {
            assert!(answer.await.unwrap().is_err());
        }
        assert_eq!(files.opened(), [(0, 0)]);
    }

    #[tokio::test]
    async fn stopping_answers_a_read_that_waits_for_the_other_device() {
        let files = FakeFiles::one(Content::Trouble(Trouble::SilenceAt(PIECE), content()));
        let stopped = CancellationToken::new();
        let queue = queue(&files, &stopped);
        let mut answers = ask(&queue, &[0, 1, 2]);
        assert!(answers.remove(0).await.unwrap().is_ok());
        stopped.cancel();
        for answer in answers {
            assert_eq!(answer.await.unwrap(), Err(CopiedFileError::Stopped));
        }
    }

    #[tokio::test]
    async fn closing_the_file_lets_go_of_it() {
        let files = FakeFiles::one(Content::File(content()));
        let queue = queue(&files, &CancellationToken::new());
        for answer in ask(&queue, &[0]) {
            answer.await.unwrap().unwrap();
        }
        drop(queue);
        while Arc::strong_count(&files) > 1 {
            tokio::task::yield_now().await;
        }
    }
}
