//! Whether the screen is locked. The desktop tells it to the login service of the system
//! (systemd-logind), and everybody can ask there.

use std::future::poll_fn;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ashpd::zbus::export::futures_core::Stream;
use ashpd::zbus::{self, Connection, OwnedObjectPath, Proxy};
use tokio::runtime::Handle;
use tokio::task::AbortHandle;

const LOGIN_SERVICE: &str = "org.freedesktop.login1";
const MANAGER_PATH: &str = "/org/freedesktop/login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";
const SESSION: &str = "org.freedesktop.login1.Session";
/// The session of this program, or else the one that its user has on the screen.
const OWN_SESSION_PATH: &str = "/org/freedesktop/login1/session/auto";

pub(super) struct ScreenLock {
    is_locked: Arc<AtomicBool>,
    follower: AbortHandle,
}

impl ScreenLock {
    /// Follows the changes in the background, so nobody who asks has to wait for the service.
    pub fn follow(runtime: &Handle) -> Self {
        let is_locked = Arc::new(AtomicBool::new(false));
        let follower = runtime.spawn(keep_current(Arc::clone(&is_locked)));
        Self {
            is_locked,
            follower: follower.abort_handle(),
        }
    }

    /// `false` also if nobody knows it.
    pub fn is_locked(&self) -> bool {
        self.is_locked.load(Ordering::Relaxed)
    }
}

impl Drop for ScreenLock {
    fn drop(&mut self) {
        self.follower.abort();
    }
}

async fn keep_current(is_locked: Arc<AtomicBool>) {
    let result = match Connection::system().await {
        Ok(connection) => follow_changes(&connection, &is_locked).await,
        Err(error) => Err(error),
    };
    is_locked.store(false, Ordering::Relaxed);
    if let Err(error) = result {
        tracing::warn!(%error, "nobody can say whether the screen is locked");
    }
}

/// Goes on for as long as the connection lasts.
async fn follow_changes(connection: &Connection, is_locked: &AtomicBool) -> zbus::Result<()> {
    let session = own_session(connection).await?;
    // The first "change" is how it is now.
    let mut changes = session.receive_property_changed("LockedHint").await;
    while let Some(change) = poll_fn(|context| Pin::new(&mut changes).poll_next(context)).await {
        is_locked.store(change.get().await?, Ordering::Relaxed);
    }
    Ok(())
}

async fn own_session(connection: &Connection) -> zbus::Result<Proxy<'static>> {
    // Changes are announced only at the path that has the id of the session in it.
    let own = Proxy::new(connection, LOGIN_SERVICE, OWN_SESSION_PATH, SESSION).await?;
    let id: String = own.get_property("Id").await?;
    let manager = Proxy::new(connection, LOGIN_SERVICE, MANAGER_PATH, MANAGER).await?;
    let path: OwnedObjectPath = manager.call("GetSession", &(id,)).await?;
    Proxy::new(connection, LOGIN_SERVICE, path, SESSION).await
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};
    use std::time::Duration;

    use super::*;

    const REAL_SESSION_PATH: &str = "/org/freedesktop/login1/session/_32";

    /// A message bus with nothing on it.
    struct Bus {
        daemon: Child,
        address: String,
    }

    impl Bus {
        fn start() -> Self {
            let mut daemon = Command::new("dbus-daemon")
                .args(["--session", "--nofork", "--print-address"])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut address = String::new();
            let mut output = BufReader::new(daemon.stdout.take().unwrap());
            output.read_line(&mut address).unwrap();
            let address = address.trim().to_owned();
            Self { daemon, address }
        }

        fn connect(&self) -> zbus::connection::Builder<'_> {
            zbus::connection::Builder::address(self.address.as_str())
        }
    }

    impl Drop for Bus {
        fn drop(&mut self) {
            self.daemon.kill().unwrap();
            self.daemon.wait().unwrap();
        }
    }

    struct FakeManager;

    #[zbus::interface(name = "org.freedesktop.login1.Manager", crate = "ashpd::zbus")]
    impl FakeManager {
        fn get_session(&self, id: &str) -> OwnedObjectPath {
            assert_eq!(id, "2");
            REAL_SESSION_PATH.try_into().unwrap()
        }
    }

    struct FakeSession {
        locked_hint: bool,
    }

    #[zbus::interface(name = "org.freedesktop.login1.Session", crate = "ashpd::zbus")]
    impl FakeSession {
        #[zbus(property)]
        fn id(&self) -> String {
            "2".to_owned()
        }

        #[zbus(property)]
        fn locked_hint(&self) -> bool {
            self.locked_hint
        }
    }

    async fn login_service(bus: &Bus) -> Connection {
        let locked_hint = false;
        let service = bus.connect().name(LOGIN_SERVICE);
        let service = service.serve_at(MANAGER_PATH, FakeManager);
        let service = service.serve_at(OWN_SESSION_PATH, FakeSession { locked_hint });
        let service = service.serve_at(REAL_SESSION_PATH, FakeSession { locked_hint });
        service.build().await.unwrap()
    }

    async fn lock_screen(service: &Connection, locked: bool) {
        let session = service.object_server();
        let session = session.interface::<_, FakeSession>(REAL_SESSION_PATH);
        let session = session.await.unwrap();
        let mut state = session.get_mut().await;
        state.locked_hint = locked;
        let emitter = session.signal_emitter();
        state.locked_hint_changed(emitter).await.unwrap();
    }

    async fn becomes(is_locked: &AtomicBool, expected: bool) {
        let changed = async {
            while is_locked.load(Ordering::Relaxed) != expected {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        };
        let in_time = tokio::time::timeout(Duration::from_secs(10), changed).await;
        assert!(in_time.is_ok(), "never became {expected}");
    }

    #[tokio::test]
    #[ignore = "needs the program dbus-daemon"]
    async fn follows_the_lock_screen() {
        let bus = Bus::start();
        let service = login_service(&bus).await;
        lock_screen(&service, true).await;
        let is_locked = Arc::new(AtomicBool::new(false));
        let connection = bus.connect().build().await.unwrap();
        let follower = tokio::spawn({
            let is_locked = Arc::clone(&is_locked);
            async move { follow_changes(&connection, &is_locked).await }
        });

        becomes(&is_locked, true).await;
        lock_screen(&service, false).await;
        becomes(&is_locked, false).await;
        lock_screen(&service, true).await;
        becomes(&is_locked, true).await;
        follower.abort();
    }

    #[tokio::test]
    #[ignore = "needs the program dbus-daemon"]
    async fn without_a_login_service_it_ends() {
        let bus = Bus::start();
        let connection = bus.connect().build().await.unwrap();
        let is_locked = AtomicBool::new(false);
        assert!(follow_changes(&connection, &is_locked).await.is_err());
        assert!(!is_locked.load(Ordering::Relaxed));
    }
}
