//! One screen for everybody who watches it.
//!
//! A phone can capture its screen only once, but several people may watch. The first one starts
//! the [`FrameSource`]. A thread of its own, the pump, takes each frame and puts it into the
//! queue of every watcher, so a slow one never holds up the others. The source stops when the
//! last one is gone.
//!
//! A frame is only useful after every frame since the last keyframe. That is why a watcher who
//! is new, or who lost a frame, gets nothing until the next keyframe.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use cdrp_application::CancellationToken;
use cdrp_application::ports::{MediaError, VideoSource, VideoSourceFactory};
use cdrp_domain::{EncodedFrame, MonitorInfo, VideoSettings};
use tokio::runtime::Handle;

use crate::callbacks::{FrameSource, FrameSourceFactory};

/// Frames that can wait for one watcher: a quarter of a second. More would only show the past.
const MAX_WAITING_FRAMES: usize = 8;
/// A source that needs longer to stop is broken.
const STOP_TIMEOUT: Duration = Duration::from_secs(5);

/// Gives every session its own view of the one screen.
pub(crate) struct SharedScreen {
    factory: Arc<dyn FrameSourceFactory>,
    /// The broadcast that is running, or the one before.
    broadcast: Mutex<Option<Arc<Broadcast>>>,
}

impl SharedScreen {
    pub fn new(factory: Arc<dyn FrameSourceFactory>) -> Self {
        Self {
            factory,
            broadcast: Mutex::default(),
        }
    }
}

impl VideoSourceFactory for SharedScreen {
    /// Does not wait for a person: Android asked for permission when sharing was turned on.
    fn create(&self, _cancel: &CancellationToken) -> Result<Box<dyn VideoSource>, MediaError> {
        let mut current = self.broadcast.lock().map_err(|_| broken_lock())?;
        if let Some(broadcast) = &*current {
            if let Some(view) = broadcast.join()? {
                return Ok(Box::new(view));
            }
            broadcast.wait_until_over()?;
        }
        let source = self.factory.create().map_err(unavailable)?;
        let broadcast = Arc::new(Broadcast::new(source));
        let view = broadcast.join()?;
        *current = Some(broadcast);
        match view {
            Some(view) => Ok(Box::new(view)),
            None => Err(unavailable("a new broadcast is already over")),
        }
    }
}

fn unavailable(reason: impl std::fmt::Display) -> MediaError {
    MediaError::CaptureUnavailable(reason.to_string())
}

fn broken_lock() -> MediaError {
    unavailable("an earlier error left the shared screen unusable")
}

/// The screen as one watcher sees it.
struct View {
    broadcast: Arc<Broadcast>,
    watcher_id: u64,
    frame_interval: Duration,
}

impl VideoSource for View {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        Ok(self.broadcast.monitors.clone())
    }

    fn start(&mut self, monitor_id: u32, settings: VideoSettings) -> Result<(), MediaError> {
        self.frame_interval = frame_interval(settings);
        self.broadcast.watch(self.watcher_id, monitor_id, settings)
    }

    fn next_frame(&mut self) -> Result<Option<EncodedFrame>, MediaError> {
        self.broadcast
            .next_frame(self.watcher_id, self.frame_interval)
    }

    fn request_keyframe(&mut self) {
        // Fails only if the broadcast is over, which `next_frame` tells.
        if let Ok(mut audience) = self.broadcast.audience() {
            audience.keyframe_wanted = true;
        }
    }

    fn update_settings(&mut self, settings: VideoSettings) -> Result<(), MediaError> {
        self.frame_interval = frame_interval(settings);
        self.broadcast.audience()?.watcher(self.watcher_id)?.asked = Some(settings);
        Ok(())
    }

    fn stop(&mut self) {
        self.broadcast.leave(self.watcher_id);
    }
}

impl Drop for View {
    fn drop(&mut self) {
        self.stop();
    }
}

fn frame_interval(settings: VideoSettings) -> Duration {
    Duration::from_secs(1) / settings.max_fps()
}

/// One run of a [`FrameSource`], from its first watcher to its last.
///
/// While it runs, only the pump calls the source, so an app does not have to expect two calls at
/// once. The lock is never held during such a call, nor while a watcher waits.
struct Broadcast {
    source: Arc<dyn FrameSource>,
    monitors: Vec<MonitorInfo>,
    audience: Mutex<Audience>,
    /// Rings when there is a new frame, and at the end.
    news: Condvar,
}

struct Audience {
    stage: Stage,
    watchers: Vec<Watcher>,
    next_id: u64,
    /// The screen to capture. There is only one picture, so the last choice counts for everybody.
    monitor_id: u32,
    settings: VideoSettings,
    keyframe_wanted: bool,
}

enum Stage {
    /// Nobody started to watch yet.
    Ready,
    Running,
    /// Everybody left, and the source is being stopped.
    Stopping,
    /// The text says why.
    Over(String),
}

/// One person who watches.
struct Watcher {
    id: u64,
    /// The quality this person asked for, once they started to watch.
    asked: Option<VideoSettings>,
    place: Place,
    frames: VecDeque<Arc<EncodedFrame>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Every frame since the last keyframe was handed out.
    UpToDate,
    /// A keyframe was requested, and nothing before it is of use.
    WaitsForKeyframe,
    /// Too slow, so frames were lost. A keyframe is requested only when this watcher comes back
    /// for more: a connection that hangs must not cost everybody else their picture quality.
    FellBehind,
}

/// What the source should do now.
struct Wishes {
    monitor_id: u32,
    settings: VideoSettings,
    keyframe: bool,
}

impl Broadcast {
    fn new(source: Arc<dyn FrameSource>) -> Self {
        Self {
            monitors: source
                .monitors()
                .into_iter()
                .map(MonitorInfo::from)
                .collect(),
            source,
            audience: Mutex::new(Audience {
                stage: Stage::Ready,
                watchers: Vec::new(),
                next_id: 0,
                monitor_id: 0,
                settings: VideoSettings::default(),
                keyframe_wanted: false,
            }),
            news: Condvar::new(),
        }
    }

    fn audience(&self) -> Result<MutexGuard<'_, Audience>, MediaError> {
        self.audience.lock().map_err(|_| broken_lock())
    }

    // ------------------------------------------------------------ for the watchers

    /// Lets one more person in, unless this broadcast is ending.
    fn join(self: &Arc<Self>) -> Result<Option<View>, MediaError> {
        let mut audience = self.audience()?;
        if matches!(audience.stage, Stage::Stopping | Stage::Over(_)) {
            return Ok(None);
        }
        let watcher_id = audience.next_id;
        audience.next_id += 1;
        audience.watchers.push(Watcher {
            id: watcher_id,
            asked: None,
            place: Place::WaitsForKeyframe,
            frames: VecDeque::new(),
        });
        Ok(Some(View {
            broadcast: Arc::clone(self),
            watcher_id,
            frame_interval: frame_interval(VideoSettings::default()),
        }))
    }

    /// Starts to hand out frames to this watcher. The first one starts the pump.
    fn watch(
        self: &Arc<Self>,
        watcher_id: u64,
        monitor_id: u32,
        settings: VideoSettings,
    ) -> Result<(), MediaError> {
        let mut audience = self.audience()?;
        let watcher = audience.watcher(watcher_id)?;
        watcher.asked = Some(settings);
        watcher.place = Place::WaitsForKeyframe;
        watcher.frames.clear();
        audience.keyframe_wanted = true;
        audience.monitor_id = monitor_id;
        if matches!(audience.stage, Stage::Ready) {
            let pump = Arc::clone(self);
            // The app is called from the new thread. It must count as a thread of the core, like
            // this one, so that `ensure_platform_thread` refuses long calls there too.
            let core = Handle::try_current().ok();
            std::thread::Builder::new()
                .name("crossdesk-screen".to_owned())
                .spawn(move || {
                    let _inside = core.as_ref().map(Handle::enter);
                    pump.run();
                })
                .map_err(unavailable)?;
            audience.stage = Stage::Running;
        }
        Ok(())
    }

    /// Waits up to `patience` for a frame.
    fn next_frame(
        &self,
        watcher_id: u64,
        patience: Duration,
    ) -> Result<Option<EncodedFrame>, MediaError> {
        let mut audience = self.audience()?;
        let watcher = audience.watcher(watcher_id)?;
        if watcher.place == Place::FellBehind {
            watcher.place = Place::WaitsForKeyframe;
            audience.keyframe_wanted = true;
        }
        let nothing_new = |audience: &mut Audience| {
            audience
                .watcher(watcher_id)
                .is_ok_and(|watcher| watcher.frames.is_empty())
        };
        let (mut audience, _) = self
            .news
            .wait_timeout_while(audience, patience, nothing_new)
            .map_err(|_| broken_lock())?;
        let frame = audience.watcher(watcher_id)?.frames.pop_front();
        // Copying a frame takes a moment, and the pump must not wait for it.
        drop(audience);
        Ok(frame.map(Arc::unwrap_or_clone))
    }

    fn leave(&self, watcher_id: u64) {
        // Also with a broken lock: the pump must not run on for somebody who is gone.
        let mut audience = self.audience.lock().unwrap_or_else(PoisonError::into_inner);
        audience.watchers.retain(|watcher| watcher.id != watcher_id);
    }

    /// The next source may only start after this one has stopped.
    fn wait_until_over(&self) -> Result<(), MediaError> {
        let (audience, _) = self
            .news
            .wait_timeout_while(self.audience()?, STOP_TIMEOUT, |audience| {
                matches!(audience.stage, Stage::Stopping)
            })
            .map_err(|_| broken_lock())?;
        match audience.stage {
            Stage::Over(_) => Ok(()),
            _ => Err(unavailable("the screen of the last session did not stop")),
        }
    }

    // ------------------------------------------------------------ the pump

    /// Runs on its own thread. However it ends, the source stops and the watchers are told.
    fn run(&self) {
        let reason = match unless_it_throws(|| self.play()) {
            Some(Ok(())) => "nobody watches any more".to_owned(),
            Some(Err(error)) => error.to_string(),
            None => "the app could not deliver its screen".to_owned(),
        };
        unless_it_throws(|| self.source.stop());
        let mut audience = self.audience.lock().unwrap_or_else(PoisonError::into_inner);
        audience.stage = Stage::Over(reason);
        self.news.notify_all();
    }

    /// Hands out frames until everybody left.
    fn play(&self) -> Result<(), MediaError> {
        let mut running: Option<(u32, VideoSettings)> = None;
        while let Some(wishes) = self.wishes()? {
            let (fps, kbps) = (wishes.settings.max_fps(), wishes.settings.bitrate_kbps());
            match running {
                Some(same) if same == (wishes.monitor_id, wishes.settings) => {}
                // An encoder can change its data rate while it runs, but not its frame rate.
                Some((monitor_id, settings))
                    if monitor_id == wishes.monitor_id && settings.max_fps() == fps =>
                {
                    self.source.update_settings(fps, kbps);
                }
                _ => self.start_source(&wishes, running)?,
            }
            running = Some((wishes.monitor_id, wishes.settings));
            if wishes.keyframe {
                self.source.request_keyframe();
            }
            if let Some(frame) = self.source.next_frame() {
                self.hand_out(frame.into())?;
            }
        }
        Ok(())
    }

    /// If the source cannot do what somebody wishes, such as 60 frames a second, everybody goes on
    /// with what ran `before`.
    fn start_source(
        &self,
        wishes: &Wishes,
        before: Option<(u32, VideoSettings)>,
    ) -> Result<(), MediaError> {
        let start = |monitor_id, settings: VideoSettings| {
            self.source
                .start(monitor_id, settings.max_fps(), settings.bitrate_kbps())
                .map_err(unavailable)
        };
        start(wishes.monitor_id, wishes.settings).or_else(|error| {
            let (monitor_id, settings) = before.ok_or(error)?;
            start(monitor_id, settings)
        })
    }

    /// Nothing, if everybody left. From then on nobody can join any more.
    fn wishes(&self) -> Result<Option<Wishes>, MediaError> {
        let mut audience = self.audience()?;
        if audience.watchers.is_empty() {
            audience.stage = Stage::Stopping;
            return Ok(None);
        }
        let highest = audience
            .watchers
            .iter()
            .filter_map(|watcher| watcher.asked)
            .reduce(highest_of);
        // Nobody asked for anything if the only one who is left did not start yet.
        if let Some(highest) = highest {
            audience.settings = highest;
        }
        Ok(Some(Wishes {
            monitor_id: audience.monitor_id,
            settings: audience.settings,
            keyframe: std::mem::take(&mut audience.keyframe_wanted),
        }))
    }

    fn hand_out(&self, frame: EncodedFrame) -> Result<(), MediaError> {
        let frame = Arc::new(frame);
        for watcher in &mut self.audience()?.watchers {
            watcher.offer(&frame);
        }
        self.news.notify_all();
        Ok(())
    }
}

/// Calls the app. Rust panics if the app throws where it must not. A debug build goes on from
/// here; a release build stops the whole app (`panic = "abort"`).
fn unless_it_throws<T>(call: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(call)).ok()
}

/// Two people can want different things: smooth motion needs more frames, sharp text more data.
fn highest_of(one: VideoSettings, other: VideoSettings) -> VideoSettings {
    VideoSettings::clamped(
        one.max_fps().max(other.max_fps()),
        one.bitrate_kbps().max(other.bitrate_kbps()),
    )
}

impl Audience {
    /// Fails for a watcher who left, and for everybody once the broadcast is over.
    fn watcher(&mut self, id: u64) -> Result<&mut Watcher, MediaError> {
        if let Stage::Over(reason) = &self.stage {
            return Err(MediaError::Other(reason.clone()));
        }
        self.watchers
            .iter_mut()
            .find(|watcher| watcher.id == id)
            .ok_or_else(|| unavailable("this watcher has left"))
    }
}

impl Watcher {
    fn offer(&mut self, frame: &Arc<EncodedFrame>) {
        if self.asked.is_none() {
            return;
        }
        if frame.keyframe {
            self.place = Place::UpToDate;
        }
        if self.place != Place::UpToDate {
            return;
        }
        if self.frames.len() >= MAX_WAITING_FRAMES {
            self.frames.clear();
            if !frame.keyframe {
                self.place = Place::FellBehind;
                return;
            }
        }
        self.frames.push_back(Arc::clone(frame));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::PhoneError;
    use crate::types::{FfiFrame, FfiMonitor};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Instant;

    const SMOOTH: (u32, u32) = (60, 6_000);
    const SHARP: (u32, u32) = (24, 20_000);

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Call {
        Create,
        /// Screen, frames per second and kbit per second.
        Start(u32, u32, u32),
        Settings(u32, u32),
        Keyframe,
        Stop,
        Stopped,
    }

    /// What goes wrong with a [`FakePhone`].
    #[derive(Default, Clone, Copy, PartialEq, Eq)]
    enum Trouble {
        #[default]
        None,
        CannotStart,
        /// Its encoder is too weak for [`SMOOTH`].
        CannotDoSmooth,
        Throws,
    }

    /// A phone whose picture changes only when the test says so. Like on Android, every source
    /// it creates is the same one.
    struct FakePhone {
        frames: Mutex<Receiver<FfiFrame>>,
        calls: Mutex<Vec<Call>>,
        trouble: Trouble,
        /// Stopping takes until something comes through here.
        gate: Mutex<Option<Receiver<()>>>,
    }

    struct Factory(Arc<FakePhone>);

    impl FrameSourceFactory for Factory {
        fn create(&self) -> Result<Arc<dyn FrameSource>, PhoneError> {
            self.0.log(Call::Create);
            Ok(self.0.clone())
        }
    }

    impl FrameSource for FakePhone {
        fn monitors(&self) -> Vec<FfiMonitor> {
            vec![FfiMonitor {
                id: 0,
                name: "Phone screen".to_owned(),
                width: 1080,
                height: 2400,
                primary: true,
            }]
        }
        fn start(&self, monitor_id: u32, fps: u32, kbps: u32) -> Result<(), PhoneError> {
            self.log(Call::Start(monitor_id, fps, kbps));
            let is_too_much = match self.trouble {
                Trouble::CannotStart => true,
                Trouble::CannotDoSmooth => fps == SMOOTH.0,
                _ => false,
            };
            if is_too_much {
                return Err(PhoneError::Failed {
                    reason: "no encoder".to_owned(),
                });
            }
            Ok(())
        }
        fn next_frame(&self) -> Option<FfiFrame> {
            assert!(self.trouble != Trouble::Throws, "the app threw something");
            let frames = self.frames.lock().unwrap();
            frames.recv_timeout(Duration::from_millis(5)).ok()
        }
        fn request_keyframe(&self) {
            self.log(Call::Keyframe);
        }
        fn update_settings(&self, fps: u32, kbps: u32) {
            self.log(Call::Settings(fps, kbps));
        }
        fn stop(&self) {
            self.log(Call::Stop);
            if let Some(gate) = self.gate.lock().unwrap().take() {
                gate.recv().unwrap();
                self.log(Call::Stopped);
            }
        }
    }

    impl FakePhone {
        fn log(&self, call: Call) {
            self.calls.lock().unwrap().push(call);
        }

        fn calls(&self) -> Vec<Call> {
            self.calls.lock().unwrap().clone()
        }

        fn count(&self, wanted: &Call) -> usize {
            self.calls().iter().filter(|call| *call == wanted).count()
        }
    }

    struct Rig {
        phone: Arc<FakePhone>,
        screen: SharedScreen,
        picture: Sender<FfiFrame>,
    }

    impl Rig {
        fn new() -> Self {
            Self::with(Trouble::None)
        }

        fn with(trouble: Trouble) -> Self {
            let (picture, frames) = channel();
            let phone = Arc::new(FakePhone {
                frames: Mutex::new(frames),
                calls: Mutex::default(),
                trouble,
                gate: Mutex::default(),
            });
            Self {
                screen: SharedScreen::new(Arc::new(Factory(phone.clone()))),
                phone,
                picture,
            }
        }

        fn join(&self) -> Box<dyn VideoSource> {
            self.screen.create(&CancellationToken::new()).unwrap()
        }

        fn watch(&self, (fps, kbps): (u32, u32)) -> Box<dyn VideoSource> {
            let mut view = self.join();
            view.start(0, VideoSettings::clamped(fps, kbps)).unwrap();
            view
        }

        fn show(&self, number: u64, keyframe: bool) {
            let frame = FfiFrame {
                data: vec![1],
                keyframe,
                width: 1080,
                height: 2400,
                timestamp_us: number,
            };
            self.picture.send(frame).unwrap();
        }
    }

    fn eventually(check: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !check() {
            assert!(Instant::now() < deadline, "condition not met in time");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The number of the next frame.
    fn next(view: &mut Box<dyn VideoSource>) -> u64 {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(frame) = view.next_frame().unwrap() {
                return frame.timestamp_us;
            }
            assert!(Instant::now() < deadline, "no frame came");
        }
    }

    /// Why the picture ended.
    fn end(view: &mut Box<dyn VideoSource>) -> String {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Err(error) = view.next_frame() {
                return error.to_string();
            }
            assert!(Instant::now() < deadline, "the picture never ended");
        }
    }

    #[test]
    fn the_first_watcher_starts_the_screen_and_the_last_one_stops_it() {
        let rig = Rig::new();
        let mut first = rig.watch(SMOOTH);
        assert_eq!(first.monitors().unwrap()[0].name, "Phone screen");
        let mut second = rig.watch(SMOOTH);
        rig.show(1, true);
        assert_eq!((next(&mut first), next(&mut second)), (1, 1));

        first.stop();
        rig.show(2, false);
        assert_eq!(next(&mut second), 2, "the other one goes on watching");
        assert_eq!(rig.phone.count(&Call::Stop), 0);
        // A session can end without a call of `stop`.
        drop(second);
        eventually(|| rig.phone.count(&Call::Stop) == 1);
        assert_eq!(rig.phone.count(&Call::Create), 1);
        assert_eq!(rig.phone.count(&Call::Start(0, 60, 6_000)), 1);
    }

    #[test]
    fn the_next_visit_waits_until_the_screen_of_the_last_one_has_stopped() {
        let rig = Rig::new();
        let (let_it_stop, gate) = channel();
        *rig.phone.gate.lock().unwrap() = Some(gate);
        let mut last_visit = rig.watch(SMOOTH);
        rig.show(1, true);
        assert_eq!(next(&mut last_visit), 1);
        drop(last_visit);
        eventually(|| rig.phone.count(&Call::Stop) == 1);

        let mut view = std::thread::scope(|scope| {
            let next_visit = scope.spawn(|| rig.watch(SMOOTH));
            std::thread::sleep(Duration::from_millis(20));
            let_it_stop.send(()).unwrap();
            next_visit.join().unwrap()
        });
        rig.show(2, true);
        assert_eq!(next(&mut view), 2);
        let start = Call::Start(0, SMOOTH.0, SMOOTH.1);
        let visit = [Call::Create, start, Call::Keyframe];
        let mut expected = visit.to_vec();
        expected.extend([Call::Stop, Call::Stopped]);
        expected.extend(visit);
        assert_eq!(rig.phone.calls(), expected);
        // Not before: this stops the screen again.
        drop(view);
    }

    #[test]
    fn someone_who_leaves_before_watching_does_not_start_the_screen() {
        let rig = Rig::new();
        drop(rig.join());
        let mut view = rig.watch(SMOOTH);
        rig.show(1, true);
        assert_eq!(next(&mut view), 1);
        assert_eq!(rig.phone.count(&Call::Stop), 0);
        assert!(!rig.phone.calls().contains(&Call::Start(0, 30, 8_000)));
    }

    #[test]
    fn a_new_watcher_gets_nothing_before_a_keyframe_and_one_is_requested() {
        let rig = Rig::new();
        let mut first = rig.watch(SMOOTH);
        rig.show(1, true);
        assert_eq!(next(&mut first), 1);
        assert_eq!(rig.phone.count(&Call::Keyframe), 1);

        let mut second = rig.watch(SMOOTH);
        eventually(|| rig.phone.count(&Call::Keyframe) == 2);
        rig.show(2, false);
        rig.show(3, true);
        rig.show(4, false);
        assert_eq!([(); 3].map(|()| next(&mut first)), [2, 3, 4]);
        assert_eq!([(); 2].map(|()| next(&mut second)), [3, 4]);
    }

    #[test]
    fn a_slow_watcher_loses_frames_up_to_the_next_keyframe_and_holds_nobody_up() {
        let rig = Rig::new();
        let mut fast = rig.watch(SMOOTH);
        let mut slow = rig.watch(SMOOTH);
        rig.show(0, true);
        assert_eq!((next(&mut fast), next(&mut slow)), (0, 0));
        // With this frame, the requests for the two who came are certainly over.
        rig.show(1, true);
        assert_eq!(next(&mut fast), 1);
        let requests = rig.phone.count(&Call::Keyframe);

        let last = 3 * MAX_WAITING_FRAMES as u64;
        for number in 2..=last {
            rig.show(number, false);
            assert_eq!(next(&mut fast), number);
        }
        assert_eq!(
            rig.phone.count(&Call::Keyframe),
            requests,
            "somebody who hangs must not cost the others their picture quality"
        );

        assert!(slow.next_frame().unwrap().is_none(), "old frames are gone");
        eventually(|| rig.phone.count(&Call::Keyframe) == requests + 1);
        rig.show(last + 1, false);
        rig.show(last + 2, true);
        assert_eq!(next(&mut slow), last + 2);
        assert_eq!(next(&mut fast), last + 1);
    }

    #[test]
    fn the_screen_runs_with_the_highest_wish_and_goes_back() {
        let rig = Rig::new();
        let mut smooth = rig.watch(SMOOTH);
        eventually(|| rig.phone.calls().contains(&Call::Start(0, 60, 6_000)));
        let mut sharp = rig.watch(SHARP);
        eventually(|| rig.phone.calls().contains(&Call::Settings(60, 20_000)));

        smooth
            .update_settings(VideoSettings::clamped(30, 8_000))
            .unwrap();
        // Another frame rate needs a new start.
        eventually(|| rig.phone.calls().contains(&Call::Start(0, 30, 20_000)));
        sharp.stop();
        eventually(|| rig.phone.calls().contains(&Call::Settings(30, 8_000)));
    }

    #[test]
    fn another_screen_is_shown_to_everybody() {
        let rig = Rig::new();
        let mut first = rig.watch(SMOOTH);
        let mut second = rig.watch(SMOOTH);
        first
            .start(7, VideoSettings::clamped(SMOOTH.0, SMOOTH.1))
            .unwrap();
        eventually(|| rig.phone.calls().contains(&Call::Start(7, 60, 6_000)));
        rig.show(1, true);
        assert_eq!((next(&mut first), next(&mut second)), (1, 1));
        assert_eq!(rig.phone.count(&Call::Stop), 0);
    }

    #[test]
    fn a_still_screen_does_not_hold_a_watcher_up() {
        let rig = Rig::new();
        let mut view = rig.watch(SMOOTH);
        let started = Instant::now();
        assert!(view.next_frame().unwrap().is_none());
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn a_screen_that_cannot_start_ends_every_session() {
        let rig = Rig::with(Trouble::CannotStart);
        let mut views = [rig.join(), rig.join()];
        // The second one can come too late, and must hear it too.
        let _ = views
            .each_mut()
            .map(|view| view.start(0, VideoSettings::default()));
        for mut view in views {
            assert!(end(&mut view).contains("no encoder"));
            assert!(view.start(0, VideoSettings::default()).is_err());
        }
        // The next one tries again.
        drop(rig.join());
        assert_eq!(rig.phone.count(&Call::Create), 2);
    }

    #[test]
    fn a_wish_that_the_phone_cannot_fulfil_ends_no_session() {
        let rig = Rig::with(Trouble::CannotDoSmooth);
        let mut views = [rig.watch(SHARP), rig.watch(SHARP)];
        rig.show(1, true);
        assert_eq!(views.each_mut().map(next), [1, 1]);

        views[0]
            .update_settings(VideoSettings::clamped(SMOOTH.0, SMOOTH.1))
            .unwrap();
        eventually(|| rig.phone.count(&Call::Start(0, 24, 20_000)) == 2);
        rig.show(2, true);
        assert_eq!(views.each_mut().map(next), [2, 2]);
        let refused = Call::Start(0, 60, 20_000);
        assert_eq!(rig.phone.count(&refused), 1, "it is not tried again");
    }

    #[test]
    fn an_app_that_throws_ends_every_session() {
        let rig = Rig::with(Trouble::Throws);
        let mut view = rig.watch(SMOOTH);
        assert!(end(&mut view).contains("could not deliver"));
        assert_eq!(rig.phone.count(&Call::Stop), 1);
    }

    #[test]
    fn a_broken_lock_ends_every_session() {
        let rig = Rig::new();
        let mut view = rig.watch(SMOOTH);
        let broadcast = rig.screen.broadcast.lock().unwrap().clone().unwrap();
        let breaking = std::thread::spawn(move || {
            let _audience = broadcast.audience.lock();
            panic!("breaks the lock");
        });
        assert!(breaking.join().is_err());

        assert!(end(&mut view).contains("unusable"));
        eventually(|| rig.phone.count(&Call::Stop) == 1);
        assert!(rig.screen.create(&CancellationToken::new()).is_err());
        view.stop();
    }
}
