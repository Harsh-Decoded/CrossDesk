//! Input of one viewer: reads the events and applies them, for as long as that viewer may control
//! this computer. Keys and buttons that are down when that ends are let go here. The viewer cannot
//! do it any more, and they would stay down for the person at this computer.

use std::sync::Arc;

use cdrp_domain::{InputEvent, KeyCode, MonitorInfo, MouseButton, Permission, PermissionSet};
use cdrp_protocol::convert::input_from_wire;
use cdrp_protocol::{StreamKind, pb, read_message};
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

use crate::ports::{ByteReceiver, InputInjector, SystemError};

const INPUT_QUEUE: usize = 512;
const MAX_INVALID_INPUT: u32 = 100;

/// Applies what arrives on `recv` until the stream or the session ends.
pub(super) async fn receive_input(
    recv: ByteReceiver,
    injector: Arc<dyn InputInjector>,
    permissions: watch::Receiver<PermissionSet>,
    monitor: watch::Receiver<MonitorInfo>,
    cancel: CancellationToken,
) {
    let (commands, queue) = mpsc::channel(INPUT_QUEUE);
    let hands = Hands {
        injector,
        permissions: permissions.clone(),
        held: Vec::new(),
    };
    // A blocking thread is never aborted. So everything is let go, whatever happens to this task.
    let worker = tokio::task::spawn_blocking(move || hands.work(queue));
    tokio::select! {
        () = cancel.cancelled() => {}
        () = read_events(recv, monitor, &commands) => {}
        () = watch_control(permissions, &commands) => {}
    }
    drop(commands);
    let _ = worker.await;
}

async fn read_events(
    mut recv: ByteReceiver,
    monitor: watch::Receiver<MonitorInfo>,
    commands: &mpsc::Sender<Command>,
) {
    let max = StreamKind::Input.max_message_bytes();
    let mut invalid = 0u32;
    while let Ok(Some(message)) = read_message::<_, pb::InputMessage>(&mut recv, max).await {
        if let Ok(event) = input_from_wire(message) {
            let target = monitor.borrow().clone();
            if commands.send(Command::Apply(event, target)).await.is_err() {
                return;
            }
            continue;
        }
        invalid += 1;
        if invalid > MAX_INVALID_INPUT {
            tracing::warn!("too many invalid input events, ignoring input stream");
            return;
        }
    }
}

/// Lets go of everything each time control is taken away. Ends with the session.
async fn watch_control(
    mut permissions: watch::Receiver<PermissionSet>,
    commands: &mpsc::Sender<Command>,
) {
    let may_control = |now: &PermissionSet| now.allows(Permission::ControlInput);
    while permissions.wait_for(|now| !may_control(now)).await.is_ok() {
        if commands.send(Command::LetGo).await.is_err()
            || permissions.wait_for(may_control).await.is_err()
        {
            return;
        }
    }
}

enum Command {
    Apply(InputEvent, MonitorInfo),
    LetGo,
}

/// Something that stays down until it is let go.
#[derive(Clone, Copy, PartialEq)]
enum Held {
    Key(KeyCode),
    Button(MouseButton),
}

impl Held {
    fn release(self) -> InputEvent {
        let pressed = false;
        match self {
            Self::Key(code) => InputEvent::Key { code, pressed },
            Self::Button(button) => InputEvent::MouseButton { button, pressed },
        }
    }
}

/// Does on this computer what one viewer does, and knows what that viewer holds down.
struct Hands {
    injector: Arc<dyn InputInjector>,
    permissions: watch::Receiver<PermissionSet>,
    held: Vec<(Held, MonitorInfo)>,
}

impl Hands {
    /// Runs on a blocking thread until nobody can send commands any more.
    fn work(mut self, mut queue: mpsc::Receiver<Command>) {
        while let Some(command) = queue.blocking_recv() {
            match command {
                // Events can wait in the queue while control is taken away.
                Command::Apply(event, monitor) if self.may_control() => {
                    self.remember(&event, &monitor);
                    self.inject(&event, &monitor);
                }
                Command::Apply(..) | Command::LetGo => self.let_go(),
            }
        }
        self.let_go();
    }

    fn may_control(&self) -> bool {
        self.permissions.borrow().allows(Permission::ControlInput)
    }

    fn remember(&mut self, event: &InputEvent, monitor: &MonitorInfo) {
        let (thing, pressed) = match event {
            InputEvent::Key { code, pressed } => (Held::Key(*code), *pressed),
            InputEvent::MouseButton { button, pressed } => (Held::Button(*button), *pressed),
            _ => return,
        };
        // A key that repeats is pressed many times and let go once.
        self.held.retain(|(held, _)| *held != thing);
        if pressed {
            self.held.push((thing, monitor.clone()));
        }
    }

    /// Lets go in the opposite order, as a hand does: the letter first, then Ctrl.
    fn let_go(&mut self) {
        while let Some((held, monitor)) = self.held.pop() {
            report(self.injector.let_go(&held.release(), &monitor));
        }
    }

    fn inject(&self, event: &InputEvent, monitor: &MonitorInfo) {
        report(self.injector.inject(event, monitor));
    }
}

fn report(result: Result<(), SystemError>) {
    if let Err(error) = result {
        tracing::debug!(%error, "input injection failed");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc as std_mpsc;
    use std::time::Duration;

    use cdrp_protocol::convert::input_to_wire;
    use cdrp_protocol::write_message;
    use tokio::io::DuplexStream;
    use tokio::task::JoinHandle;

    use super::*;

    const KEY_A: u32 = 30;
    const SHIFT: u32 = 42;
    const WAIT: Duration = Duration::from_secs(10);

    struct Recorder(std_mpsc::Sender<InputEvent>);

    impl InputInjector for Recorder {
        fn inject(&self, event: &InputEvent, _monitor: &MonitorInfo) -> Result<(), SystemError> {
            let sent = self.0.send(event.clone());
            sent.map_err(|error| SystemError::Other(error.to_string()))
        }
    }

    /// Does not do what is only let go, like a phone.
    struct Phone {
        does: Recorder,
        forgets: Recorder,
    }

    impl InputInjector for Phone {
        fn inject(&self, event: &InputEvent, monitor: &MonitorInfo) -> Result<(), SystemError> {
            self.does.inject(event, monitor)
        }

        fn let_go(&self, release: &InputEvent, monitor: &MonitorInfo) -> Result<(), SystemError> {
            self.forgets.inject(release, monitor)
        }
    }

    struct Rig {
        viewer: DuplexStream,
        permissions: watch::Sender<PermissionSet>,
        injected: std_mpsc::Receiver<InputEvent>,
        cancel: CancellationToken,
        task: JoinHandle<()>,
    }

    fn start() -> Rig {
        let (injector, injected) = std_mpsc::channel();
        start_with(Arc::new(Recorder(injector)), injected)
    }

    /// `injected` is what the injector does.
    fn start_with(
        injector: Arc<dyn InputInjector>,
        injected: std_mpsc::Receiver<InputEvent>,
    ) -> Rig {
        let (viewer, recv) = tokio::io::duplex(4096);
        let (permissions, allowed) = watch::channel(PermissionSet::all());
        let (_, monitor) = watch::channel(MonitorInfo {
            id: 1,
            name: "Main".to_owned(),
            x: 0,
            y: 0,
            width: 100,
            height: 100,
            primary: true,
        });
        let cancel = CancellationToken::new();
        let task = tokio::spawn(receive_input(
            Box::new(recv),
            injector,
            allowed,
            monitor,
            cancel.clone(),
        ));
        Rig {
            viewer,
            permissions,
            injected,
            cancel,
            task,
        }
    }

    impl Rig {
        async fn send(&mut self, event: InputEvent) {
            let max = StreamKind::Input.max_message_bytes();
            write_message(&mut self.viewer, &input_to_wire(&event), max)
                .await
                .unwrap();
        }

        /// Sends an event and waits until this computer has it.
        async fn press(&mut self, event: InputEvent) {
            self.send(event.clone()).await;
            assert!(self.next() == Some(event));
        }

        /// The next event of this computer, or nothing when the worker is gone.
        fn next(&self) -> Option<InputEvent> {
            tokio::task::block_in_place(|| self.injected.recv_timeout(WAIT).ok())
        }
    }

    fn key(code: u32, pressed: bool) -> InputEvent {
        let code = KeyCode::new(code).unwrap();
        InputEvent::Key { code, pressed }
    }

    fn right_button(pressed: bool) -> InputEvent {
        let button = MouseButton::Right;
        InputEvent::MouseButton { button, pressed }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_aborted_task_lets_go_of_what_is_down() {
        let mut rig = start();
        rig.press(key(SHIFT, true)).await;
        rig.press(right_button(true)).await;
        rig.task.abort();
        assert!(rig.next() == Some(right_button(false)));
        assert!(rig.next() == Some(key(SHIFT, false)));
        assert!(rig.next().is_none());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_key_is_let_go_once_and_only_when_it_is_down() {
        let mut rig = start();
        rig.press(key(KEY_A, true)).await;
        rig.press(key(KEY_A, true)).await;
        rig.press(key(SHIFT, true)).await;
        rig.press(key(SHIFT, false)).await;
        rig.cancel.cancel();
        rig.task.await.unwrap();
        assert!(rig.injected.try_iter().collect::<Vec<_>>() == [key(KEY_A, false)]);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn what_is_down_is_let_go_as_soon_as_control_is_taken_away() {
        let mut rig = start();
        rig.press(key(KEY_A, true)).await;
        rig.permissions.send_replace(PermissionSet::view_only());
        assert!(rig.next() == Some(key(KEY_A, false)));

        rig.send(key(SHIFT, true)).await;
        drop(rig.viewer);
        rig.task.await.unwrap();
        assert_eq!(rig.injected.try_iter().count(), 0);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_phone_hears_that_a_press_is_let_go_and_not_done() {
        let (does, done) = std_mpsc::channel();
        let (forgets, forgotten) = std_mpsc::channel();
        let phone = Phone {
            does: Recorder(does),
            forgets: Recorder(forgets),
        };
        let mut rig = start_with(Arc::new(phone), done);
        let next_forgotten = || tokio::task::block_in_place(|| forgotten.recv_timeout(WAIT).ok());

        rig.press(right_button(true)).await;
        rig.permissions.send_replace(PermissionSet::view_only());
        assert!(next_forgotten() == Some(right_button(false)));

        rig.permissions.send_replace(PermissionSet::all());
        rig.press(right_button(true)).await;
        rig.cancel.cancel();
        rig.task.await.unwrap();
        assert!(next_forgotten() == Some(right_button(false)));
        assert_eq!(rig.injected.try_iter().count(), 0);
    }
}
