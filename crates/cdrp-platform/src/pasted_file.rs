//! A copied file that a program reads while it pastes, for systems that wait for each answer.

use std::sync::Arc;
use std::time::Duration;

use cdrp_application::CancellationToken;
use cdrp_application::copied_files::OpenFile;
use cdrp_application::ports::{CopiedFileError, CopiedFiles};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

/// The other device is given up much earlier when it sends nothing. This is for a slow network, and
/// for a file that waits for its turn.
const LONGEST_READ: Duration = Duration::from_secs(5 * 60);

/// A program that ended without closing the file must not keep a connection busy.
const LONGEST_PAUSE: Duration = Duration::from_secs(30);

/// The reading itself runs as a task, which ends when this is dropped.
#[derive(Debug)]
pub(crate) struct PastedFile {
    size: u64,
    questions: mpsc::UnboundedSender<Question>,
}

#[derive(Debug)]
struct Question {
    start: u64,
    length: usize,
    answer: oneshot::Sender<Result<Vec<u8>, CopiedFileError>>,
}

impl PastedFile {
    /// `None` if there is no file at this place of the list. Nothing can be read after `stop`.
    pub(crate) fn open(
        files: Arc<dyn CopiedFiles>,
        place: usize,
        runtime: &Handle,
        stop: CancellationToken,
    ) -> Option<Self> {
        let size = files.list().file_size(place)?;
        let (questions, inbox) = mpsc::unbounded_channel();
        let reading = answer(files, place, inbox);
        runtime.spawn(stop.run_until_cancelled_owned(reading));
        Some(Self { size, questions })
    }

    pub(crate) const fn size(&self) -> u64 {
        self.size
    }

    /// The bytes from `start` on. There are fewer than `length` only at the end of the file.
    ///
    /// Waits for the network, so it must not be called from async code.
    pub(crate) fn read(&self, start: u64, length: usize) -> Result<Vec<u8>, CopiedFileError> {
        let (answer, answered) = oneshot::channel();
        let question = Question {
            start,
            length,
            answer,
        };
        // Only a stop ends the task before the file is closed.
        let asked = self.questions.send(question);
        asked.map_err(|_| CopiedFileError::Stopped)?;
        let answer = answered.blocking_recv();
        answer.map_err(|_| CopiedFileError::Stopped)?
    }
}

async fn answer(
    files: Arc<dyn CopiedFiles>,
    place: usize,
    mut questions: mpsc::UnboundedReceiver<Question>,
) {
    // This opens nothing yet: the first read does. So after a pause, or when a read took too long,
    // it begins again where the program goes on.
    while let Some(mut file) = OpenFile::new(Arc::clone(&files), place) {
        while let Ok(question) = timeout(LONGEST_PAUSE, questions.recv()).await {
            let Some(question) = question else {
                return;
            };
            let reading = file.read(question.start, question.length);
            let bytes = timeout(LONGEST_READ, reading).await;
            let took_too_long = bytes.is_err();
            // Nobody waits for it if the program has ended.
            let _ = question
                .answer
                .send(bytes.unwrap_or(Err(CopiedFileError::Silent)));
            if took_too_long {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::mpsc as blocking;

    use async_trait::async_trait;
    use cdrp_application::ports::CopiedFileReader;
    use cdrp_domain::copied_files::{CopiedEntry, CopiedList, EntryKind};

    use super::*;

    const CONTENT: &[u8] = b"0123456789";

    /// One file that arrives byte by byte, up to `sent`. After that the other device is silent.
    struct Fake {
        list: CopiedList,
        sent: usize,
        opened_at: Mutex<Vec<u64>>,
        /// Told each time that somebody waits for the silent device.
        waits: blocking::Sender<()>,
        /// As many as there are readers, and one more.
        readers: Arc<()>,
    }

    struct Bytes {
        next: usize,
        sent: usize,
        waits: blocking::Sender<()>,
        _reader: Arc<()>,
    }

    #[async_trait]
    impl CopiedFiles for Fake {
        fn list(&self) -> &CopiedList {
            &self.list
        }

        async fn open(
            &self,
            _place: usize,
            start: u64,
        ) -> Result<Box<dyn CopiedFileReader>, CopiedFileError> {
            self.opened_at.lock().unwrap().push(start);
            Ok(Box::new(Bytes {
                next: usize::try_from(start).unwrap(),
                sent: self.sent,
                waits: self.waits.clone(),
                _reader: Arc::clone(&self.readers),
            }))
        }
    }

    #[async_trait]
    impl CopiedFileReader for Bytes {
        async fn next(&mut self) -> Result<Option<Vec<u8>>, CopiedFileError> {
            if self.next == self.sent && self.sent < CONTENT.len() {
                self.waits.send(()).unwrap();
                std::future::pending::<()>().await;
            }
            let byte = CONTENT.get(self.next).map(|byte| vec![*byte]);
            self.next += 1;
            Ok(byte)
        }
    }

    fn fake(sent: usize) -> (Arc<Fake>, blocking::Receiver<()>) {
        let entry = |size| CopiedEntry {
            name: "a.txt".to_owned(),
            folder: None,
            kind: EntryKind::File { size },
            modified: None,
        };
        let (waits, waiting) = blocking::channel();
        let fake = Fake {
            list: CopiedList::new(vec![entry(CONTENT.len() as u64), entry(0)]).unwrap(),
            sent,
            opened_at: Mutex::default(),
            waits,
            readers: Arc::default(),
        };
        (Arc::new(fake), waiting)
    }

    fn runtime() -> tokio::runtime::Runtime {
        let mut builder = tokio::runtime::Builder::new_multi_thread();
        builder.worker_threads(1).enable_time().build().unwrap()
    }

    #[test]
    fn a_program_reads_where_it_likes() {
        let runtime = runtime();
        let (files, _) = fake(CONTENT.len());
        let stop = CancellationToken::new();
        let file = PastedFile::open(files.clone(), 0, runtime.handle(), stop.clone()).unwrap();
        assert_eq!(file.size(), 10);
        assert_eq!(file.read(0, 4).unwrap(), b"0123");
        assert_eq!(file.read(4, 100).unwrap(), b"456789");
        assert_eq!(file.read(10, 4).unwrap(), b"");
        assert_eq!(file.read(8, 1).unwrap(), b"8");
        assert_eq!(*files.opened_at.lock().unwrap(), [0, 8]);
        assert!(PastedFile::open(files, 2, runtime.handle(), stop).is_none());
    }

    #[test]
    fn stopping_ends_a_wait_for_the_network() {
        let runtime = runtime();
        let (files, waiting) = fake(3);
        let stop = CancellationToken::new();
        let file = PastedFile::open(files, 0, runtime.handle(), stop.clone()).unwrap();
        let reading = std::thread::spawn(move || (file.read(0, 4), file.read(0, 1)));
        waiting.recv().unwrap();
        stop.cancel();
        let stopped = Err(CopiedFileError::Stopped);
        assert_eq!(reading.join().unwrap(), (stopped.clone(), stopped));
    }

    #[test]
    fn nothing_can_be_read_after_the_stop() {
        let runtime = runtime();
        let (files, _) = fake(CONTENT.len());
        let stop = CancellationToken::new();
        stop.cancel();
        for place in [0, 1] {
            let file = PastedFile::open(files.clone(), place, runtime.handle(), stop.clone());
            let answer = file.unwrap().read(0, 1);
            assert_eq!(answer, Err(CopiedFileError::Stopped));
        }
    }

    #[test]
    fn a_runtime_that_is_gone_is_an_error_and_no_panic() {
        let runtime = runtime();
        let (files, _) = fake(CONTENT.len());
        let (handle, stop) = (runtime.handle().clone(), CancellationToken::new());
        let before = PastedFile::open(files.clone(), 0, &handle, stop.clone()).unwrap();
        drop(runtime);
        let after = PastedFile::open(files, 0, &handle, stop).unwrap();
        assert_eq!(before.read(0, 1), Err(CopiedFileError::Stopped));
        assert_eq!(after.read(0, 1), Err(CopiedFileError::Stopped));
    }

    async fn ask(file: &PastedFile, start: u64) -> Result<Vec<u8>, CopiedFileError> {
        let (answer, answered) = oneshot::channel();
        let length = 2;
        let question = Question {
            start,
            length,
            answer,
        };
        file.questions.send(question).unwrap();
        answered.await.unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn a_program_that_reads_no_more_keeps_no_connection() {
        let (files, _) = fake(CONTENT.len());
        let stop = CancellationToken::new();
        let file = PastedFile::open(files.clone(), 0, &Handle::current(), stop).unwrap();
        assert_eq!(ask(&file, 0).await.unwrap(), b"01");
        tokio::time::sleep(LONGEST_PAUSE / 2).await;
        assert_eq!(Arc::strong_count(&files.readers), 2);
        tokio::time::sleep(LONGEST_PAUSE).await;
        assert_eq!(Arc::strong_count(&files.readers), 1);

        assert_eq!(ask(&file, 2).await.unwrap(), b"23");
        assert_eq!(*files.opened_at.lock().unwrap(), [0, 2]);
    }

    #[tokio::test(start_paused = true)]
    async fn no_read_takes_forever() {
        let (files, _waiting) = fake(3);
        let stop = CancellationToken::new();
        let file = PastedFile::open(files, 0, &Handle::current(), stop).unwrap();
        assert_eq!(ask(&file, 2).await, Err(CopiedFileError::Silent));
        assert_eq!(ask(&file, 0).await.unwrap(), b"01");
    }
}
