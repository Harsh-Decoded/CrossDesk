//! Work on files, away from the threads that must never wait.

use std::time::Duration;

use cdrp_application::ports::CopiedFileError;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use tokio::time::timeout;

/// For a network drive that does not answer. The other device gives up after 30 seconds. It should
/// hear the reason before that.
const LIMIT: Duration = Duration::from_secs(20);

/// Something that is being done on a thread that may wait for a drive.
///
/// Whoever wants the result can go away at any time without waiting.
pub(super) struct Background<T: Send + 'static> {
    /// `None` once the result was taken.
    work: Option<JoinHandle<Result<T, CopiedFileError>>>,
    runtime: Handle,
}

impl<T: Send + 'static> Background<T> {
    pub(super) fn start(
        work: impl FnOnce() -> Result<T, CopiedFileError> + Send + 'static,
    ) -> Self {
        let runtime = Handle::current();
        Self {
            work: Some(runtime.spawn_blocking(work)),
            runtime,
        }
    }

    /// The result, once. Nothing is lost if somebody stops waiting for it and asks again.
    pub(super) async fn result(&mut self) -> Result<T, CopiedFileError> {
        let work = self.work.as_mut().ok_or(CopiedFileError::Unreadable)?;
        let result = timeout(LIMIT, work)
            .await
            .map_err(|_| CopiedFileError::Unreadable)?;
        self.work = None;
        result.map_err(|_| CopiedFileError::Unreadable)?
    }
}

impl<T: Send + 'static> Drop for Background<T> {
    fn drop(&mut self) {
        // There can be an open file in the result, and closing it can wait for the drive, too.
        if let Some(work) = self.work.take() {
            self.runtime.spawn_blocking(move || drop(work));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread::{self, ThreadId};
    use std::time::Instant;

    use super::*;

    #[tokio::test]
    async fn a_drive_that_does_not_answer_is_given_up() {
        let (answer, no_answer) = mpsc::channel::<()>();
        let mut work = Background::start(move || {
            let _ = no_answer.recv();
            Ok("late")
        });
        tokio::time::pause();
        let later = tokio::time::advance(LIMIT + Duration::from_secs(1));
        let (result, ()) = tokio::join!(work.result(), later);
        assert_eq!(result, Err(CopiedFileError::Unreadable));
        tokio::time::resume();

        // It woke up after all, and somebody still wants to know.
        drop(answer);
        assert_eq!(work.result().await, Ok("late"));
        assert_eq!(work.result().await, Err(CopiedFileError::Unreadable));
    }

    #[tokio::test]
    async fn going_away_does_not_wait_for_the_drive() {
        let (answer, no_answer) = mpsc::channel::<()>();
        let work = Background::start(move || {
            let _ = no_answer.recv();
            Ok(())
        });
        let started = Instant::now();
        drop(work);
        assert!(started.elapsed() < Duration::from_secs(1));
        drop(answer);
    }

    /// Tells on which thread it was dropped, as a file is closed.
    struct OpenedFile(mpsc::Sender<ThreadId>);

    impl Drop for OpenedFile {
        fn drop(&mut self) {
            let _ = self.0.send(thread::current().id());
        }
    }

    #[tokio::test]
    async fn a_file_that_nobody_reads_is_closed_elsewhere() {
        let (closed, closed_on) = mpsc::channel();
        let work = Background::start(move || Ok(OpenedFile(closed)));
        while !work.work.as_ref().unwrap().is_finished() {
            tokio::task::yield_now().await;
        }
        // Also on a thread that does not belong to Tokio.
        let gone_on = thread::spawn(move || {
            drop(work);
            thread::current().id()
        });
        let gone_on = gone_on.join().unwrap();
        let closed_on = closed_on.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_ne!(closed_on, gone_on);
    }
}
