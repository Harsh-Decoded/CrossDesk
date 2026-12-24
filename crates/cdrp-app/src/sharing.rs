//! Being reachable: others see and control this device, after the person here allowed it.

mod door;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use cdrp_application::host::{ActiveSessionInfo, HostDependencies, HostService, HostSound};
use cdrp_application::ports::{
    ConsentDecision, ConsentPrompt, ConsentRequest, HostEvent, HostObserver, InputInjector,
    SoundRecorder, VideoSourceFactory,
};
use cdrp_discovery::Advertisement;
use cdrp_domain::{DeviceName, PermissionSet, Platform, SessionId};
use cdrp_presentation::{Ask, Notice, People, Person, Presenter, Right, Rights, Side};
use cdrp_transport::QuicListener;
use serde::Deserialize;
use tokio::sync::oneshot;
use uuid::Uuid;

pub(crate) use self::door::Door;
use crate::error::{AppError, AppResult};
use crate::files::Files;
use crate::{App, AppListener};

/// How often to try a port again that this app gave up just now.
const PORT_CHECK_INTERVAL: Duration = Duration::from_millis(20);

const OFF_FOR_EVERYONE: &str = "This is switched off in the settings, for everyone.";

/// What an app does when others connect, beside showing the new state.
pub trait HostScreen: Send + Sync {
    /// Someone waits for an answer: [`App::answer`]. The question is in the state until then.
    fn someone_asks(&self, ask: &Ask, notice: &Notice);
    fn connected(&self, person: &Person, notice: &Notice);
}

/// What an app hands in so that its screen can be shared.
pub struct HostPorts {
    pub video: Arc<dyn VideoSourceFactory>,
    pub input: Arc<dyn InputInjector>,
    /// Without it nobody is offered to hear this device.
    pub sound: Option<Arc<dyn SoundRecorder>>,
    pub screen: Arc<dyn HostScreen>,
}

impl std::fmt::Debug for HostPorts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostPorts").finish_non_exhaustive()
    }
}

/// The answer of the person at this device to an [`Ask`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub allow: bool,
    pub rights: Rights,
    /// Let this device in without asking from now on.
    pub always: bool,
}

/// This device, ready to be shared.
pub(crate) struct Host {
    service: HostService,
    asking: Arc<Asking>,
}

impl App {
    /// Hands in what is needed to share this screen. This ends what was shared before.
    pub fn share_with(&self, ports: HostPorts) {
        self.stop_sharing();
        if !self.presenter.brand().purpose.can_be_seen() {
            return;
        }
        let asking = Arc::new(Asking {
            presenter: Arc::clone(&self.presenter),
            listener: Arc::clone(&self.listener),
            screen: Arc::clone(&ports.screen),
            question: Mutex::default(),
        });
        let service = HostService::new(
            HostDependencies {
                video: ports.video,
                input: ports.input,
                clipboard: self.clipboard.clone(),
                copied_files: self.copied_files.clone(),
                sound: ports.sound.map(|recorder| HostSound {
                    recorder,
                    partners: Arc::clone(&self.sound_partners),
                }),
                consent: asking.clone(),
                trust: self.trust.clone(),
                downloads: Arc::clone(&self.received),
                audit: self.audit.clone(),
                observer: Arc::new(Visitors {
                    presenter: Arc::clone(&self.presenter),
                    listener: Arc::clone(&self.listener),
                    screen: ports.screen,
                    files: Arc::clone(&self.files),
                    can_be_controlled: Arc::clone(&self.can_be_controlled),
                }),
            },
            self.settings().host_policy(),
        );
        if let Ok(mut host) = self.host.lock() {
            *host = Some(Host { service, asking });
        }
    }

    /// Instead of [`Self::share_with`], if this system does not let the app see its screen.
    pub fn cannot_share(&self) {
        self.show_problem(self.presenter.no_screen_notice());
    }

    /// Lets others connect again, if that was chosen before the app was closed.
    pub fn resume_sharing(&self) {
        let changing = self.settings.changing();
        let settings = self.settings();
        if !settings.hosting_enabled || self.host().is_none() || self.is_reachable() {
            return;
        }
        match self.bind(settings.port) {
            Ok(door) => self.open_door(door),
            Err(_) => self.show_problem(self.presenter.port_taken_notice(settings.port)),
        }
        drop(changing);
        self.listener.changed();
    }

    fn show_problem(&self, problem: Notice) {
        if let Ok(mut door) = self.door.lock() {
            door.problem = Some(problem);
        }
    }

    /// Nobody can connect any more, until [`Self::share_with`]. The settings stay as they are.
    /// Does not wait until those who are connected left, see [`Self::quit`].
    pub fn stop_sharing(&self) {
        self.close_door();
        if let Ok(mut host) = self.host.lock() {
            *host = None;
        }
        self.listener.changed();
    }

    /// Call this before the app ends: like [`Self::stop_sharing`], but everybody who is connected
    /// was told when it returns. That takes about a second at most.
    pub fn quit(&self) {
        self.stop_sharing();
        self.wait_until_everybody_left();
    }

    pub(crate) fn wait_until_everybody_left(&self) {
        // Taken out first: others must be able to use the door meanwhile.
        let closed = match self.door.lock() {
            Ok(mut door) => door.take_closed(),
            Err(_) => return,
        };
        for door in closed {
            door.wait_until_empty();
        }
    }

    pub fn is_reachable(&self) -> bool {
        self.door.lock().is_ok_and(|door| door.is_open())
    }

    pub(crate) fn host(&self) -> Option<HostService> {
        let host = self.host.lock().ok()?;
        host.as_ref().map(|host| host.service.clone())
    }

    /// Why others cannot connect or see this screen, although they should.
    pub(crate) fn sharing_problem(&self) -> Option<Notice> {
        self.door.lock().ok()?.problem.clone()
    }

    /// Takes the port, so that nobody else gets it. Nobody can connect before [`Self::open_door`].
    ///
    /// Waits for a port that this app itself still holds for a moment, because its last people
    /// are being told that it is over.
    pub(crate) fn bind(&self, port: u16) -> AppResult<QuicListener> {
        if self.host().is_none() {
            return Err(AppError::Invalid(self.presenter.no_screen_notice().title));
        }
        // quinn needs the runtime when an endpoint is created.
        let _inside = self.runtime.enter();
        loop {
            match QuicListener::bind(&self.identity, port) {
                Ok(listener) => return Ok(listener),
                Err(_) if self.may_hold_a_port() => std::thread::sleep(PORT_CHECK_INTERVAL),
                Err(error) => {
                    let taken = self.presenter.port_taken_notice(port);
                    return Err(AppError::failed(&taken.text, error));
                }
            }
        }
    }

    fn may_hold_a_port(&self) -> bool {
        self.door.lock().is_ok_and(|door| door.may_hold_a_port())
    }

    pub(crate) fn open_door(&self, listener: QuicListener) {
        let Some(host) = self.host() else {
            return;
        };
        if let Ok(mut door) = self.door.lock() {
            door.open(listener, host, &self.runtime);
        }
        self.announce();
    }

    /// Ends every session, because nobody can reach this device any more.
    pub(crate) fn close_door(&self) {
        let was_open = self.door.lock().is_ok_and(|mut door| door.close());
        if let (true, Some(discovery)) = (was_open, &self.discovery) {
            discovery.stop_advertising();
        }
    }

    /// Tells the network the name of this device and where it is reached.
    pub(crate) fn announce(&self) {
        let Some(discovery) = &self.discovery else {
            return;
        };
        let settings = self.settings();
        let advertisement = Advertisement {
            fingerprint: self.fingerprint(),
            name: DeviceName::sanitize_or_default(&settings.device_name),
            platform: Platform::current(),
            port: settings.port,
        };
        if let Err(error) = discovery.advertise(&advertisement) {
            tracing::warn!(%error, "this device cannot announce itself on the network");
        }
    }

    // ------------------------------------------------------------ people who are connected

    pub(crate) fn sessions(&self) -> Vec<ActiveSessionInfo> {
        self.host().map(|host| host.sessions()).unwrap_or_default()
    }

    pub fn people(&self) -> People {
        self.people_of(&self.sessions())
    }

    pub(crate) fn people_of(&self, sessions: &[ActiveSessionInfo]) -> People {
        let can_be_controlled = self.can_be_controlled.load(Ordering::Relaxed);
        self.presenter.people(sessions, can_be_controlled)
    }

    /// Whether others can really use the mouse and keyboard here now. They can, unless the app
    /// says no: on Android it depends on a switch in the settings of the system.
    ///
    /// This only changes what the screens say. The rights of the people stay as they are.
    pub fn set_can_be_controlled(&self, can: bool) {
        if self.can_be_controlled.swap(can, Ordering::Relaxed) != can {
            self.listener.changed();
        }
    }

    /// The question that waits for an answer.
    pub(crate) fn question(&self) -> Option<Ask> {
        let host = self.host.lock().ok()?;
        host.as_ref()?.asking.question()
    }

    /// Answers a question. Too late, nothing happens: the other device was already told.
    pub fn answer(&self, ask_id: &str, answer: Answer) {
        let asking = match self.host.lock() {
            Ok(host) => host.as_ref().map(|host| Arc::clone(&host.asking)),
            Err(_) => None,
        };
        if let Some(asking) = asking {
            asking.answer(ask_id, answer);
        }
    }

    pub fn end_person(&self, session: &str) -> AppResult<()> {
        let id = session_id(session)?;
        match self.host() {
            Some(host) if host.end_session(&id) => Ok(()),
            _ => Err(AppError::SessionOver),
        }
    }

    pub fn end_everyone(&self) {
        if let Some(host) = self.host() {
            host.end_all_sessions();
        }
    }

    /// Turns one right of a connected person on or off, at once and only for this session.
    ///
    /// The other rights stay as they are now, not as a screen last saw them. So two quick clicks,
    /// or two windows, cannot undo each other.
    pub fn allow(&self, session: &str, right: Right, on: bool) -> AppResult<()> {
        let id = session_id(session)?;
        if on && !self.is_for_anyone(right) {
            return Err(AppError::invalid(OFF_FOR_EVERYONE));
        }
        let host = self.host().ok_or(AppError::SessionOver)?;
        let _one_at_a_time = self.allowing.lock().unwrap_or_else(PoisonError::into_inner);
        let person = host.sessions().into_iter().find(|it| it.session_id == id);
        let now = person.ok_or(AppError::SessionOver)?.permissions;
        let rights = Rights::from(now).with(right, on);
        if host.set_session_permissions(&id, rights.into()) {
            Ok(())
        } else {
            Err(AppError::SessionOver)
        }
    }

    /// The settings can switch a right off for everybody. Then nobody can get it.
    fn is_for_anyone(&self, right: Right) -> bool {
        let settings = self.settings();
        match right {
            Right::Hear => settings.sound_enabled,
            Right::Control => true,
            Right::Clipboard => settings.clipboard_enabled,
            Right::Files => settings.file_transfer_enabled,
        }
    }
}

/// The ID of a session, as the screens send it back.
pub(crate) fn session_id(text: &str) -> AppResult<SessionId> {
    Uuid::parse_str(text)
        .map(SessionId::from_uuid)
        .map_err(|_| AppError::SessionOver)
}

/// Asks the person at this device. The core asks one question at a time.
struct Asking {
    presenter: Arc<Presenter>,
    listener: Arc<dyn AppListener>,
    screen: Arc<dyn HostScreen>,
    question: Mutex<Option<Question>>,
}

struct Question {
    ask: Ask,
    answer: oneshot::Sender<ConsentDecision>,
}

impl Asking {
    fn question(&self) -> Option<Ask> {
        let question = self.question.lock().ok()?;
        question.as_ref().map(|question| question.ask.clone())
    }

    fn take(&self, ask_id: &str) -> Option<Question> {
        let taken = self
            .question
            .lock()
            .ok()?
            .take_if(|question| question.ask.id == ask_id);
        if taken.is_some() {
            self.listener.changed();
        }
        taken
    }

    fn answer(&self, ask_id: &str, answer: Answer) {
        let Some(question) = self.take(ask_id) else {
            return;
        };
        let decision = if answer.allow {
            ConsentDecision::Accept {
                permissions: PermissionSet::from(answer.rights),
                trust_device: answer.always,
            }
        } else {
            ConsentDecision::Deny
        };
        // Fails if the other device left just now.
        let _ = question.answer.send(decision);
    }
}

#[async_trait]
impl ConsentPrompt for Asking {
    async fn ask(&self, request: ConsentRequest) -> ConsentDecision {
        let ask = self.presenter.ask(&request);
        let (sender, answer) = oneshot::channel();
        match self.question.lock() {
            Ok(mut question) => {
                *question = Some(Question {
                    ask: ask.clone(),
                    answer: sender,
                });
            }
            Err(_) => return ConsentDecision::Deny,
        }
        self.listener.changed();
        let notice = self.presenter.someone_asks_notice(&ask.name);
        self.screen.someone_asks(&ask, &notice);
        answer.await.unwrap_or(ConsentDecision::Deny)
    }

    fn dismiss(&self, id: &str) {
        self.take(id);
    }
}

/// Watches the people who are connected to this device.
struct Visitors {
    presenter: Arc<Presenter>,
    listener: Arc<dyn AppListener>,
    screen: Arc<dyn HostScreen>,
    files: Arc<Files>,
    can_be_controlled: Arc<AtomicBool>,
}

impl HostObserver for Visitors {
    fn on_host_event(&self, event: HostEvent) {
        match event {
            HostEvent::Transfer(update) => return self.files.update(&update, Side::Host),
            HostEvent::SessionStarted(session) => {
                self.files.session_started(session.session_id);
                let can_be_controlled = self.can_be_controlled.load(Ordering::Relaxed);
                let person = self.presenter.person(&session, can_be_controlled);
                let notice = self.presenter.connected_notice(&person);
                self.screen.connected(&person, &notice);
            }
            HostEvent::SessionEnded { session_id, .. } => self.files.forget_session(session_id),
            HostEvent::PermissionsChanged { .. } | HostEvent::AuthenticationFailed { .. } => {}
        }
        self.listener.changed();
    }
}
