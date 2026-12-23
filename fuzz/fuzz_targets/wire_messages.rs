//! Everything a peer can send on the wire: framed protobuf for every stream, then the
//! conversion into domain types. Must never panic or allocate beyond the stream limit.
#![no_main]

use cdrp_protocol::convert::{
    frame_from_wire, input_from_wire, monitor_from_wire, sound_from_wire, sound_problem_from_wire,
};
use cdrp_protocol::pb;
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::StreamKind;
use cdrp_protocol::framing::decode_frame;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&tag, rest)) = data.split_first() else {
        return;
    };
    let Some(kind) = StreamKind::from_tag(tag) else {
        return;
    };
    let max = kind.max_message_bytes();
    match kind {
        StreamKind::Control => {
            let Ok((message, _)) = decode_frame::<pb::ControlMessage>(rest, max) else {
                return;
            };
            match message.body {
                Some(Body::SessionStarted(started)) => {
                    started.monitors.into_iter().for_each(|monitor| {
                        monitor_from_wire(monitor);
                    });
                }
                Some(Body::SoundStatus(status)) => {
                    sound_problem_from_wire(&status);
                }
                _ => {}
            }
        }
        StreamKind::Input => {
            if let Ok((message, _)) = decode_frame::<pb::InputMessage>(rest, max) {
                let _ = input_from_wire(message);
            }
        }
        StreamKind::Video => {
            if let Ok((frame, _)) = decode_frame::<pb::VideoFrame>(rest, max) {
                frame_from_wire(frame);
            }
        }
        StreamKind::Sound => {
            if let Ok((packet, _)) = decode_frame::<pb::SoundPacket>(rest, max) {
                let _ = sound_from_wire(&packet);
            }
        }
        StreamKind::File => {
            let _ = decode_frame::<pb::FileOffer>(rest, max);
            let _ = decode_frame::<pb::FileMessage>(rest, max);
        }
    }
});
