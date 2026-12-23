//! What a recording is really connected to.
//!
//! PipeWire connects a recording to an output or to a microphone, and the person at the computer
//! can change that in a mixer. Nobody tells the recording about it: it has to look itself.

use std::collections::{HashMap, HashSet};

use pipewire as pw;
use pw::registry::GlobalObject;
use pw::spa::utils::dict::DictRef;
use pw::types::ObjectType;

/// The class of loudspeakers and headphones. What can be recorded from them is what they play.
const OUTPUT: &str = "Audio/Sink";

/// From one node to another one, by their numbers.
struct Link {
    from: u32,
    to: u32,
}

/// All outputs and all links that PipeWire told about.
#[derive(Default)]
pub(super) struct Links {
    outputs: HashSet<u32>,
    links: HashMap<u32, Link>,
}

impl Links {
    pub(super) fn add(&mut self, object: &GlobalObject<&DictRef>) {
        let Some(properties) = object.props else {
            return;
        };
        let node = |key| properties.get(key)?.parse().ok();
        match object.type_ {
            ObjectType::Node => self.add_node(object.id, properties.get(*pw::keys::MEDIA_CLASS)),
            ObjectType::Link => {
                let from = node(*pw::keys::LINK_OUTPUT_NODE);
                let to = node(*pw::keys::LINK_INPUT_NODE);
                if let (Some(from), Some(to)) = (from, to) {
                    self.links.insert(object.id, Link { from, to });
                }
            }
            _ => {}
        }
    }

    fn add_node(&mut self, node: u32, class: Option<&str>) {
        if class == Some(OUTPUT) {
            self.outputs.insert(node);
        }
    }

    pub(super) fn remove(&mut self, object: u32) {
        self.outputs.remove(&object);
        self.links.remove(&object);
    }

    /// Whether outputs, and nothing else, lead to this node.
    pub(super) fn only_from_outputs(&self, node: u32) -> bool {
        let mut sources = self
            .links
            .values()
            .filter(|link| link.to == node)
            .peekable();
        sources.peek().is_some() && sources.all(|link| self.outputs.contains(&link.from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEAKERS: u32 = 30;
    const MICROPHONE: u32 = 31;
    const RECORDING: u32 = 40;

    fn links(from: &[u32]) -> Links {
        let mut links = Links::default();
        links.add_node(SPEAKERS, Some("Audio/Sink"));
        links.add_node(MICROPHONE, Some("Audio/Source"));
        links.add_node(RECORDING, Some("Stream/Input/Audio"));
        for (id, from) in (50..).zip(from.iter().copied()) {
            let to = RECORDING;
            links.links.insert(id, Link { from, to });
        }
        links
    }

    #[test]
    fn only_an_output_may_be_recorded() {
        assert!(links(&[SPEAKERS, SPEAKERS]).only_from_outputs(RECORDING));
        assert!(!links(&[]).only_from_outputs(RECORDING));
        assert!(!links(&[MICROPHONE]).only_from_outputs(RECORDING));
        assert!(!links(&[SPEAKERS, MICROPHONE]).only_from_outputs(RECORDING));
        assert!(!links(&[99]).only_from_outputs(RECORDING), "unknown");
        assert!(!links(&[SPEAKERS]).only_from_outputs(MICROPHONE));
    }

    #[test]
    fn what_is_gone_does_not_count() {
        let mut links = links(&[MICROPHONE, SPEAKERS]);
        links.remove(50);
        assert!(links.only_from_outputs(RECORDING));
        links.remove(SPEAKERS);
        assert!(!links.only_from_outputs(RECORDING));
    }
}
