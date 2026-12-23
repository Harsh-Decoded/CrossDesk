//! Records what this computer plays.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use cdrp_application::CancellationToken;
use cdrp_application::ports::{SoundError, SoundRecorder};
use cdrp_application::sound::SoundIntake;
use pipewire as pw;
use pw::properties::properties;
use pw::registry::{Listener, Registry};
use pw::spa;
use pw::spa::param::ParamType;
use pw::spa::pod::{Object, Pod, Property};
use pw::spa::utils::{Choice, ChoiceEnum, ChoiceFlags, Direction};
use pw::stream::{Stream, StreamFlags, StreamRc};

use super::links::Links;
use super::{Connection, LastUse, failed, format_parameter, parameter_bytes};

/// An output gives sound all the time, also silence. If nothing comes for so long, there is none.
/// It is long enough for a change from one output to another.
const NOTHING_COMES: Duration = Duration::from_secs(2);
/// Blocks of sound that can wait for this thread. PipeWire makes two if it is not asked, and then
/// a thread that is late by 30 ms loses sound.
const WAITING_BLOCKS: i32 = 32;

pub(crate) struct PipeWireRecorder;

impl SoundRecorder for PipeWireRecorder {
    fn record(&self, to: SoundIntake, stop: &CancellationToken) -> Result<(), SoundError> {
        let connection = Connection::open()?;
        let hearing = Rc::new(RefCell::new(Hearing::new(to)));
        let registry = connection.core.get_registry().map_err(no_recording)?;
        let _links_listener = learn_links(&registry, &hearing);
        while !stop.is_cancelled() {
            record_with_one_stream(&connection, &hearing, stop)?;
        }
        Ok(())
    }
}

fn no_recording(error: pw::Error) -> SoundError {
    failed("no recording", error)
}

fn learn_links(registry: &Registry, hearing: &Rc<RefCell<Hearing>>) -> Listener {
    registry
        .add_listener_local()
        .global({
            let hearing = Rc::clone(hearing);
            move |object| hearing.borrow_mut().links.add(object)
        })
        .global_remove({
            let hearing = Rc::clone(hearing);
            move |id| hearing.borrow_mut().links.remove(id)
        })
        .register()
}

fn record_with_one_stream(
    connection: &Connection,
    hearing: &Rc<RefCell<Hearing>>,
    stop: &CancellationToken,
) -> Result<(), SoundError> {
    let stream = StreamRc::new(
        connection.core.clone(),
        "Sound for other devices",
        // There is no wish for a short delay (`node.latency`) on purpose. PipeWire would change its
        // rhythm for all apps, and an app whose rhythm changes twice within 100 ms can go silent.
        properties! {
            *pw::keys::MEDIA_TYPE => "Audio",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::STREAM_CAPTURE_SINK => "true",
        },
    )
    .map_err(no_recording)?;
    let _stream_listener = stream
        .add_local_listener_with_user_data(Rc::clone(hearing))
        .process(|stream, hearing| hearing.borrow_mut().hear(stream))
        .register()
        .map_err(no_recording)?;
    connect(&stream).map_err(no_recording)?;
    let last_heard = hearing.borrow().last_heard.clone();
    let hearing = Rc::clone(hearing);
    connection.run(&stream, stop, last_heard, move || {
        hearing.borrow().tell_if_nothing_comes();
    })
}

fn connect(stream: &Stream) -> Result<(), pw::Error> {
    let parameters = [format_parameter()?, blocks_parameter()?];
    let mut parameters = parameters
        .iter()
        .filter_map(|bytes| Pod::from_bytes(bytes))
        .collect::<Vec<_>>();
    stream.connect(
        Direction::Input,
        None,
        StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS,
        &mut parameters,
    )
}

fn blocks_parameter() -> Result<Vec<u8>, pw::Error> {
    let blocks = ChoiceEnum::Range {
        default: WAITING_BLOCKS,
        min: 2,
        max: WAITING_BLOCKS,
    };
    let blocks = Choice(ChoiceFlags::empty(), blocks);
    parameter_bytes(Object {
        type_: spa::utils::SpaTypes::ObjectParamBuffers.as_raw(),
        id: ParamType::Buffers.as_raw(),
        properties: vec![Property::new(
            spa::sys::SPA_PARAM_BUFFERS_buffers,
            spa::pod::Value::Choice(spa::pod::ChoiceValue::Int(blocks)),
        )],
    })
}

/// Gives on what the stream records, if it is what an output plays.
struct Hearing {
    to: SoundIntake,
    links: Links,
    last_heard: LastUse,
    samples: Vec<i16>,
}

impl Hearing {
    fn new(to: SoundIntake) -> Self {
        Self {
            to,
            links: Links::default(),
            last_heard: LastUse::now(),
            samples: Vec::new(),
        }
    }

    fn hear(&mut self, stream: &Stream) {
        while let Some(mut block) = stream.dequeue_buffer() {
            if !self.links.only_from_outputs(stream.node_id()) {
                continue;
            }
            let Some(data) = block.datas_mut().first_mut() else {
                continue;
            };
            let start = data.chunk().offset() as usize;
            let end = start + data.chunk().size() as usize;
            if let Some(bytes) = data.data().and_then(|bytes| bytes.get(start..end)) {
                self.give_on(bytes);
            }
        }
    }

    fn give_on(&mut self, bytes: &[u8]) {
        let (samples, _) = bytes.as_chunks();
        self.samples.clear();
        self.samples
            .extend(samples.iter().map(|bytes| i16::from_le_bytes(*bytes)));
        self.last_heard.renew();
        self.to.output_found();
        self.to.sound(&self.samples);
    }

    fn tell_if_nothing_comes(&self) {
        if self.last_heard.elapsed() > NOTHING_COMES {
            self.to.no_output();
        }
    }
}
