//! Everything a peer can send on the wire: framed protobuf for every stream, then the
//! conversion into domain types. Must never panic or allocate beyond the stream limit.
#![no_main]

use cdrp_protocol::convert::{frame_from_wire, input_from_wire, monitor_from_wire};
use cdrp_protocol::pb;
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
            if let Ok((message, _)) = decode_frame::<pb::ControlMessage>(rest, max)
                && let Some(pb::control_message::Body::SessionStarted(started)) = message.body
            {
                started.monitors.into_iter().for_each(|monitor| {
                    monitor_from_wire(monitor);
                });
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
        StreamKind::File => {
            let _ = decode_frame::<pb::FileOffer>(rest, max);
            let _ = decode_frame::<pb::FileMessage>(rest, max);
        }
    }
});
