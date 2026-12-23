//! Everything a peer can send on the wire: framed protobuf for every stream, then the
//! conversion into domain types. Must never panic or allocate beyond the stream limit.
#![no_main]

use std::collections::HashSet;

use cdrp_domain::copied_files::{CopiedList, NameRules};
use cdrp_protocol::convert::{
    copied_entry_from_wire, frame_from_wire, input_from_wire, monitor_from_wire, sound_from_wire,
    sound_problem_from_wire,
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
        StreamKind::CopiedFileList => {
            if let Ok((list, _)) = decode_frame::<pb::CopiedFileList>(rest, max) {
                check_copied_files(list);
            }
        }
        StreamKind::CopiedFile => {
            let _ = decode_frame::<pb::CopiedFileRequest>(rest, max);
            let _ = decode_frame::<pb::CopiedFilePiece>(rest, max);
        }
    }
});

/// Whatever the other side sends as a list: no two paths are the same afterwards, and none leads
/// out of the folder where somebody pastes.
fn check_copied_files(list: pb::CopiedFileList) {
    let entries = list.entries.into_iter().map(copied_entry_from_wire).collect();
    let Ok(list) = CopiedList::new(entries) else {
        return;
    };
    list.title();
    for (rules, separators) in [
        (NameRules::Unix, &['/', '\0'][..]),
        (NameRules::Windows, &['/', '\\', ':', '\0'][..]),
    ] {
        let list = list.clone().with_names_for(rules);
        let mut paths = HashSet::new();
        for place in 0..list.entries().len() {
            let path = list.path_of(place);
            assert!(!path.is_empty());
            for name in &path {
                assert!(!matches!(*name, "" | "." | "..") && !name.contains(separators));
            }
            let mut path = path.join("/");
            if rules == NameRules::Windows {
                path = path.to_lowercase();
            }
            assert!(paths.insert(path), "two entries have the same path");
        }
    }
}
