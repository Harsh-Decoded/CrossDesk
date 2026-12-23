//! Devices that knock at the same time. Each one shakes hands on its own, so that one that vanishes
//! in the middle does not keep the others waiting.

use std::time::Duration;

use cdrp_application::ports::TransportError;
use tokio::task::JoinSet;

use crate::{QuicConnection, other};

/// More than ever come at once by themselves, and few enough for a small phone.
const MOST_AT_ONCE: usize = 32;
/// On a local network this takes far less than a second. Lost packets are sent again meanwhile.
const TIME_LIMIT: Duration = Duration::from_secs(10);

type Finished = Result<QuicConnection, TransportError>;

#[derive(Debug, Default)]
pub(crate) struct Handshakes {
    running: JoinSet<Finished>,
}

impl Handshakes {
    /// Refuses the device at once when too many are there already.
    pub(crate) fn start(&mut self, incoming: quinn::Incoming) {
        if self.running.len() < MOST_AT_ONCE {
            self.running.spawn(shake_hands(incoming));
        } else {
            tracing::debug!("too many handshakes at once, refusing one");
            incoming.refuse();
        }
    }

    /// The next one that is over, well or not. `None` if none is running.
    pub(crate) async fn next(&mut self) -> Option<Finished> {
        let finished = self.running.join_next().await?;
        Some(finished.unwrap_or_else(|error| Err(other(error))))
    }
}

async fn shake_hands(incoming: quinn::Incoming) -> Finished {
    match tokio::time::timeout(TIME_LIMIT, incoming).await {
        Ok(Ok(connection)) => QuicConnection::new(connection),
        Ok(Err(error)) => Err(TransportError::Connect(error.to_string())),
        Err(_) => Err(TransportError::Connect(
            "the handshake took too long".to_owned(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;
    use std::sync::Arc;

    use cdrp_application::ports::{Dialer, Listener};
    use cdrp_security::DeviceIdentity;
    use tokio::net::UdpSocket;
    use tokio::sync::mpsc;

    use super::*;
    use crate::{QuicDialer, QuicListener};

    /// Shorter than [`TIME_LIMIT`]: whoever is in by then did not wait for somebody else.
    const AT_ONCE: Duration = Duration::from_secs(5);

    fn localhost() -> SocketAddr {
        "127.0.0.1:0".parse().unwrap()
    }

    fn listener() -> QuicListener {
        QuicListener::bind_to(&DeviceIdentity::generate().unwrap(), localhost()).unwrap()
    }

    fn dialer() -> QuicDialer {
        QuicDialer::new(&DeviceIdentity::generate().unwrap()).unwrap()
    }

    /// A network where nothing comes back from `listener`. Tells of each packet that got there.
    async fn one_way_to(listener: SocketAddr) -> (SocketAddr, mpsc::UnboundedReceiver<()>) {
        let relay = UdpSocket::bind(localhost()).await.unwrap();
        let address = relay.local_addr().unwrap();
        let (arrived, packets) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let mut packet = vec![0; 2000];
            while let Ok((size, from)) = relay.recv_from(&mut packet).await {
                if from != listener {
                    relay.send_to(&packet[..size], listener).await.unwrap();
                    let _ = arrived.send(());
                }
            }
        });
        (address, packets)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_device_that_vanishes_does_not_keep_others_waiting() {
        let listener = listener();
        let address = listener.local_address().unwrap();
        let (dead_end, mut packets) = one_way_to(address).await;
        tokio::spawn(async move { dialer().dial(dead_end).await.map(drop) });
        packets.recv().await.unwrap();

        let honest = dialer();
        let (accepted, dialed) = tokio::time::timeout(AT_ONCE, async {
            tokio::join!(listener.accept(), honest.dial(address))
        })
        .await
        .expect("somebody else kept this device waiting");
        assert!(accepted.unwrap().is_ok());
        assert!(dialed.is_ok());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn one_too_many_is_refused_at_once() {
        let listener = Arc::new(listener());
        let address = listener.local_address().unwrap();
        let accepting = Arc::clone(&listener);
        tokio::spawn(async move { while accepting.accept().await.is_some() {} });
        let (dead_end, _packets) = one_way_to(address).await;
        let vanishing = Arc::new(dialer());
        for _ in 0..MOST_AT_ONCE {
            let vanishing = Arc::clone(&vanishing);
            tokio::spawn(async move { vanishing.dial(dead_end).await.map(drop) });
        }

        let honest = dialer();
        let refused = tokio::time::timeout(AT_ONCE, async {
            loop {
                // The first tries may still come before the crowd.
                if let Err(refused) = honest.dial(address).await {
                    return refused;
                }
            }
        });
        let refused = refused.await.expect("a full house must say so");
        assert!(matches!(refused, TransportError::Busy), "{refused}");
    }
}
