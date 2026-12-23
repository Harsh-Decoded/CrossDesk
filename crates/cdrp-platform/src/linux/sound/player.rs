//! Plays the sound of another device.

use std::sync::Arc;

use cdrp_application::CancellationToken;
use cdrp_application::ports::{SoundError, SoundPlayer};
use cdrp_application::sound::SoundBuffer;
use cdrp_domain::sound::{CHANNELS, SAMPLE_RATE};
use pipewire as pw;
use pw::properties::properties;
use pw::spa::pod::Pod;
use pw::spa::utils::Direction;
use pw::stream::{Stream, StreamFlags, StreamRc};

use super::{Connection, LastUse, MOMENT_BYTES, failed, format_parameter};

/// Moments to play at once: 21 ms. PipeWire itself starts with the same number, so other apps
/// notice nothing.
const BLOCK: usize = 1024;
/// PipeWire asks for no more at once, unless someone changed its limit. Then it asks again.
const LARGEST_BLOCK: usize = 8192;

pub(crate) struct PipeWirePlayer;

impl SoundPlayer for PipeWirePlayer {
    fn play(&self, from: Arc<SoundBuffer>, stop: &CancellationToken) -> Result<(), SoundError> {
        let connection = Connection::open()?;
        while !stop.is_cancelled() {
            play_with_one_stream(&connection, Arc::clone(&from), stop)?;
        }
        Ok(())
    }
}

fn play_with_one_stream(
    connection: &Connection,
    from: Arc<SoundBuffer>,
    stop: &CancellationToken,
) -> Result<(), SoundError> {
    let no_player = |error| failed("no player", error);
    let stream = StreamRc::new(
        connection.core.clone(),
        "Sound of another device",
        // There is no `media.role` on purpose: all apps with the same role share one volume.
        properties! {
            *pw::keys::MEDIA_TYPE => "Audio",
            *pw::keys::MEDIA_CATEGORY => "Playback",
            *pw::keys::NODE_LATENCY => format!("{BLOCK}/{SAMPLE_RATE}"),
        },
    )
    .map_err(no_player)?;
    let last_played = LastUse::now();
    let mut samples = vec![0; LARGEST_BLOCK * CHANNELS];
    let _listener = stream
        .add_local_listener_with_user_data(last_played.clone())
        .process(move |stream, last_played| {
            last_played.renew();
            play_next(stream, &from, &mut samples);
        })
        .register()
        .map_err(no_player)?;
    connect(&stream).map_err(no_player)?;
    connection.run(&stream, stop, last_played, || {})
}

fn connect(stream: &Stream) -> Result<(), pw::Error> {
    let format = format_parameter()?;
    let format = Pod::from_bytes(&format).ok_or(pw::Error::CreationFailed)?;
    // `RT_PROCESS` calls back on the thread of the sound card. Without it all sound would wait for
    // one more block.
    stream.connect(
        Direction::Output,
        None,
        StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS | StreamFlags::RT_PROCESS,
        &mut [format],
    )
}

/// Runs on the thread of the sound card, so it has to be quick.
fn play_next(stream: &Stream, from: &SoundBuffer, samples: &mut [i16]) {
    let Some(mut block) = stream.dequeue_buffer() else {
        return;
    };
    let wanted = match block.requested() as usize {
        // PipeWire did not say.
        0 => BLOCK * CHANNELS,
        moments => moments * CHANNELS,
    };
    let Some(data) = block.datas_mut().first_mut() else {
        return;
    };
    let (places, _) = data.data().unwrap_or_default().as_chunks_mut();
    let wanted = wanted.min(places.len()).min(samples.len());
    let samples = samples.get_mut(..wanted).unwrap_or_default();
    from.fill(samples);
    for (place, sample) in places.iter_mut().zip(samples.iter()) {
        *place = sample.to_le_bytes();
    }
    let chunk = data.chunk_mut();
    *chunk.offset_mut() = 0;
    *chunk.stride_mut() = MOMENT_BYTES as i32;
    *chunk.size_mut() = (wanted * size_of::<i16>()) as u32;
}
