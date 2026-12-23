//! Records and plays sound with PipeWire.

mod links;
mod player;
mod recorder;

use std::cell::Cell;
use std::fmt::Display;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use cdrp_application::CancellationToken;
use cdrp_application::ports::SoundError;
use cdrp_domain::sound::{CHANNELS, SAMPLE_RATE};
use pipewire as pw;
use pw::spa;
use pw::spa::param::ParamType;
use pw::spa::param::audio::{AudioFormat, AudioInfoRaw, MAX_CHANNELS};
use pw::spa::pod::serialize::PodSerializer;
use pw::spa::pod::{Object, Value};
use pw::stream::StreamRc;

pub(crate) use self::player::PipeWirePlayer;
pub(crate) use self::recorder::PipeWireRecorder;

/// How often a stream looks whether it should end.
const LOOK_AGAIN: Duration = Duration::from_millis(50);
/// A stream that is without an output for so long ends, and a new one takes its place. After
/// WirePlumber, which connects streams and outputs, was started again, it connects only new ones.
const FORGOTTEN: Duration = Duration::from_secs(10);
/// Bytes of one sample for each ear.
const MOMENT_BYTES: usize = CHANNELS * size_of::<i16>();

/// A connection to PipeWire, with the loop on which PipeWire calls back.
struct Connection {
    /// First, because it has to go before the core: it is in a list that the core frees.
    _listener: pw::core::Listener,
    mainloop: pw::main_loop::MainLoopRc,
    core: pw::core::CoreRc,
    is_lost: Rc<Cell<bool>>,
}

impl Connection {
    fn open() -> Result<Self, SoundError> {
        Self::try_open().map_err(|error| failed("no connection", error))
    }

    fn try_open() -> Result<Self, pw::Error> {
        pw::init();
        let mainloop = pw::main_loop::MainLoopRc::new(None)?;
        let context = pw::context::ContextRc::new(&mainloop, None)?;
        let core = context.connect_rc(None)?;
        let is_lost = Rc::new(Cell::new(false));
        let listener = core
            .add_listener_local()
            .error({
                let is_lost = Rc::clone(&is_lost);
                move |id, _, code, _| {
                    // Every other error is about one stream, for example that there is no output
                    // at the moment. The stream gets over it by itself.
                    if id == pw::core::PW_ID_CORE && code == -libc::EPIPE {
                        is_lost.set(true);
                    }
                }
            })
            .register();
        Ok(Self {
            _listener: listener,
            mainloop,
            core,
            is_lost,
        })
    }

    /// Lets a stream run until `stop` fires or PipeWire forgot it. Calls `look` again and again.
    fn run(
        &self,
        stream: &StreamRc,
        stop: &CancellationToken,
        last_use: LastUse,
        look: impl Fn() + 'static,
    ) -> Result<(), SoundError> {
        last_use.renew();
        let timer = self.mainloop.loop_().add_timer({
            let (mainloop, is_lost) = (self.mainloop.clone(), Rc::clone(&self.is_lost));
            let (stream, stop) = (stream.clone(), stop.clone());
            move |_| {
                look();
                if stop.is_cancelled() || is_lost.get() || last_use.elapsed() > FORGOTTEN {
                    // The stream has to end first. After the loop, PipeWire would call it back on
                    // another thread. It is an error only for a stream that ended already.
                    let _ = stream.disconnect();
                    mainloop.quit();
                }
            }
        });
        let started = timer.update_timer(Some(LOOK_AGAIN), Some(LOOK_AGAIN));
        started
            .into_result()
            .map_err(|error| failed("no timer", error))?;
        self.mainloop.run();
        if self.is_lost.get() {
            return Err(failed("no connection", "PipeWire ended"));
        }
        Ok(())
    }
}

/// When a stream last had something to do with an output. It never waits, so the thread of the
/// sound card may use it.
#[derive(Clone)]
struct LastUse {
    start: Instant,
    milliseconds: Arc<AtomicU64>,
}

impl LastUse {
    fn now() -> Self {
        Self {
            start: Instant::now(),
            milliseconds: Arc::default(),
        }
    }

    fn renew(&self) {
        let milliseconds = self.start.elapsed().as_millis() as u64;
        self.milliseconds.store(milliseconds, Ordering::Relaxed);
    }

    fn elapsed(&self) -> Duration {
        let last = Duration::from_millis(self.milliseconds.load(Ordering::Relaxed));
        self.start.elapsed().saturating_sub(last)
    }
}

fn failed(what: &str, why: impl Display) -> SoundError {
    SoundError(format!("{what}: {why}"))
}

/// The one format of [`cdrp_domain::sound`]. PipeWire converts from and to it.
fn format_parameter() -> Result<Vec<u8>, pw::Error> {
    let mut positions = [0; MAX_CHANNELS];
    let ears = [
        spa::sys::SPA_AUDIO_CHANNEL_FL,
        spa::sys::SPA_AUDIO_CHANNEL_FR,
    ];
    for (position, ear) in positions.iter_mut().zip(ears) {
        *position = ear;
    }
    let mut format = AudioInfoRaw::new();
    format.set_format(AudioFormat::S16LE);
    format.set_rate(SAMPLE_RATE);
    format.set_channels(CHANNELS as u32);
    format.set_position(positions);
    parameter_bytes(Object {
        type_: spa::utils::SpaTypes::ObjectParamFormat.as_raw(),
        id: ParamType::EnumFormat.as_raw(),
        properties: format.into(),
    })
}

fn parameter_bytes(parameter: Object) -> Result<Vec<u8>, pw::Error> {
    let bytes = std::io::Cursor::new(Vec::new());
    let (bytes, _) = PodSerializer::serialize(bytes, &Value::Object(parameter))
        .map_err(|_| pw::Error::CreationFailed)?;
    Ok(bytes.into_inner())
}
