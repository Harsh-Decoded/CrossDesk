//! The app's connection to the SYSTEM agent.

use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use crate::agent_protocol::{AgentReply, AgentRequest, read_message, write_message};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AgentError {
    /// The agent did not get the request, so it is safe to try another way.
    #[error("cannot reach the agent: {0}")]
    NotReached(String),
    /// Nobody knows whether the agent did what it was asked. Doing it again could do it twice.
    #[error("no reply from the agent: {0}")]
    NoReply(String),
}

/// A pipe has no time limit. So a thread waits for the agent, and the app waits for the thread
/// only for a while.
#[derive(Debug)]
pub struct AgentConnection {
    requests: Sender<Vec<u8>>,
    replies: Receiver<Result<AgentReply, AgentError>>,
}

impl AgentConnection {
    /// The pipe is closed after `idle` without a request, because a new agent cannot start while
    /// the app still has the pipe of the old one.
    pub fn new(
        mut pipe: impl Read + Write + Send + 'static,
        idle: Duration,
    ) -> Result<Self, AgentError> {
        let (requests, to_send) = channel::<Vec<u8>>();
        let (received, replies) = channel();
        std::thread::Builder::new()
            .name("agent-connection".to_owned())
            .spawn(move || {
                let mut is_first = true;
                while let Ok(request) = to_send.recv_timeout(idle) {
                    let reply = exchange(&mut pipe, &request, is_first);
                    if received.send(reply).is_err() {
                        return;
                    }
                    is_first = false;
                }
            })
            .map_err(|error| AgentError::NotReached(error.to_string()))?;
        Ok(Self { requests, replies })
    }

    /// After an error the connection is of no use any more.
    pub fn ask(&self, request: &AgentRequest, wait: Duration) -> Result<AgentReply, AgentError> {
        self.requests
            .send(request.encode())
            .map_err(|error| AgentError::NotReached(error.to_string()))?;
        match self.replies.recv_timeout(wait) {
            Ok(reply) => reply,
            Err(RecvTimeoutError::Timeout) => Err(AgentError::NoReply("it hangs".to_owned())),
            // The thread was idle for too long, and ended before it saw the request.
            Err(RecvTimeoutError::Disconnected) => Err(AgentError::NotReached("idle".to_owned())),
        }
    }
}

fn exchange(
    pipe: &mut (impl Read + Write),
    request: &[u8],
    is_first: bool,
) -> Result<AgentReply, AgentError> {
    write_message(pipe, request).map_err(|error| AgentError::NotReached(error.to_string()))?;
    let reply = read_message(pipe).map_err(|error| {
        // The agent hangs up on a program that is not installed next to it.
        if is_first {
            AgentError::NotReached(format!("it did not accept this program ({error})"))
        } else {
            AgentError::NoReply(error.to_string())
        }
    })?;
    AgentReply::decode(&reply).map_err(|error| AgentError::NoReply(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    const WAIT: Duration = Duration::from_secs(5);
    const REQUEST: AgentRequest = AgentRequest::SignInAccess(None);

    /// The two directions of a pipe to an agent.
    struct Pipe<Requests, Replies> {
        requests: Requests,
        replies: Replies,
    }

    impl<Requests, Replies: Read> Read for Pipe<Requests, Replies> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.replies.read(buffer)
        }
    }

    impl<Requests: Write, Replies> Write for Pipe<Requests, Replies> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.requests.write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.requests.flush()
        }
    }

    fn connect(
        requests: impl Write + Send + 'static,
        replies: impl Read + Send + 'static,
    ) -> AgentConnection {
        AgentConnection::new(Pipe { requests, replies }, WAIT).unwrap()
    }

    fn written(replies: &[AgentReply]) -> io::Cursor<Vec<u8>> {
        let mut bytes = Vec::new();
        for reply in replies {
            write_message(&mut bytes, &reply.encode()).unwrap();
        }
        io::Cursor::new(bytes)
    }

    #[test]
    fn one_connection_serves_many_requests() {
        let failed = AgentReply::Failed("busy".to_owned());
        let agent = connect(io::sink(), written(&[AgentReply::Done, failed.clone()]));
        assert_eq!(agent.ask(&REQUEST, WAIT), Ok(AgentReply::Done));
        assert_eq!(agent.ask(&REQUEST, WAIT), Ok(failed));
    }

    #[test]
    fn a_request_that_was_not_sent_may_go_another_way() {
        let (agent_is_gone, requests) = io::pipe().unwrap();
        drop(agent_is_gone);
        let answer = connect(requests, io::empty()).ask(&REQUEST, WAIT);
        assert!(matches!(answer, Err(AgentError::NotReached(_))));
    }

    #[test]
    fn a_program_that_the_agent_refuses_may_go_another_way() {
        let answer = connect(io::sink(), io::empty()).ask(&REQUEST, WAIT);
        assert!(matches!(answer, Err(AgentError::NotReached(_))));
    }

    #[test]
    fn an_agent_that_ends_before_it_replies_may_have_done_it() {
        let agent = connect(io::sink(), written(&[AgentReply::Done]));
        assert_eq!(agent.ask(&REQUEST, WAIT), Ok(AgentReply::Done));
        let answer = agent.ask(&REQUEST, WAIT);
        assert!(matches!(answer, Err(AgentError::NoReply(_))));
    }

    #[test]
    fn an_agent_that_hangs_does_not_hold_up_the_app() {
        let (no_reply_yet, _agent) = io::pipe().unwrap();
        let answer = connect(io::sink(), no_reply_yet).ask(&REQUEST, Duration::from_millis(50));
        assert!(matches!(answer, Err(AgentError::NoReply(_))));
    }

    #[test]
    fn a_connection_that_is_not_used_is_closed() {
        let (mut agent, requests) = io::pipe().unwrap();
        let replies = io::empty();
        let app = AgentConnection::new(Pipe { requests, replies }, Duration::from_millis(10));
        // Reads until the other end is closed.
        assert_eq!(agent.read_to_end(&mut Vec::new()).unwrap(), 0);
        let answer = app.unwrap().ask(&REQUEST, WAIT);
        assert!(matches!(answer, Err(AgentError::NotReached(_))));
    }
}
