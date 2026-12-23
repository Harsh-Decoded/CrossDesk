//! What a shared Wayland screen shows right now. The PipeWire thread reports it, and each
//! viewer looks at it with or without the mouse pointer.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use cdrp_application::ports::RawFrame;

use super::pointer::PointerShape;

/// What the desktop says about the pointer while it is on this screen.
pub(super) struct PointerNews {
    pub at: (i32, i32),
    /// Only when it has changed.
    pub shape: Option<PointerShape>,
}

/// The newest shape of the pointer. All screens of a portal session have it together, because the
/// desktop sends a shape only once, to the screen that shows it.
pub(super) type LastShape = Arc<Mutex<Option<Arc<PointerShape>>>>;

#[derive(Default)]
pub(super) struct LiveScreen {
    state: Mutex<State>,
    changed: Condvar,
    pointer_shape: LastShape,
}

#[derive(Default)]
struct State {
    picture: Option<Arc<RawFrame>>,
    /// `None` while the pointer is not on this screen.
    pointer_at: Option<(i32, i32)>,
    changes: Changes,
}

/// Counts what has changed, so that each viewer can tell what is new to it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Changes {
    picture: u64,
    pointer: u64,
}

impl LiveScreen {
    pub fn new(pointer_shape: LastShape) -> Self {
        Self {
            pointer_shape,
            ..Self::default()
        }
    }

    /// `pointer` is `None` when it is not on this screen, `picture` when only the pointer
    /// has changed.
    pub fn update(&self, pointer: Option<PointerNews>, picture: Option<RawFrame>) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if let Some(picture) = picture {
            state.picture = Some(Arc::new(picture));
            state.changes.picture += 1;
        }
        let pointer_at = pointer.as_ref().map(|pointer| pointer.at);
        let new_shape = pointer.and_then(|pointer| pointer.shape);
        if pointer_at != state.pointer_at || new_shape.is_some() {
            state.pointer_at = pointer_at;
            state.changes.pointer += 1;
        }
        // Without a real monitor, GNOME starts with an empty shape for a pointer that can be
        // seen, so an empty shape counts only after another one.
        if let Some(shape) = new_shape
            && let Ok(mut last) = self.pointer_shape.lock()
            && (last.is_some() || !shape.is_empty())
        {
            *last = Some(Arc::new(shape));
        }
        self.changed.notify_all();
    }

    /// Forgets the old picture before a new stream begins.
    pub fn start_over(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.picture = None;
            state.pointer_at = None;
        }
    }
}

/// One viewer's look at a screen.
pub(super) struct ScreenView {
    screen: Arc<LiveScreen>,
    pub pointer_shown: bool,
    seen: Changes,
}

impl ScreenView {
    pub fn new(screen: Arc<LiveScreen>, pointer_shown: bool) -> Self {
        Self {
            screen,
            pointer_shown,
            seen: Changes::default(),
        }
    }

    /// The newest picture, with the pointer on it if this viewer wants to see it. `None` when
    /// nothing changed within `timeout`.
    pub fn next_frame(&mut self, timeout: Duration) -> Option<RawFrame> {
        let state = self.screen.state.lock().ok()?;
        let (state, _) = self
            .screen
            .changed
            .wait_timeout_while(state, timeout, |state| {
                state.picture.is_none() || self.visible_changes(state) == self.seen
            })
            .ok()?;
        let changes = self.visible_changes(&state);
        let picture = state.picture.clone().filter(|_| changes != self.seen)?;
        let pointer_at = state.pointer_at.filter(|_| self.pointer_shown);
        drop(state);

        self.seen = changes;
        // A copy, because the pointer can move while nothing else changes.
        let mut frame = RawFrame::clone(&picture);
        if let Some(at) = pointer_at {
            let shape = self.screen.pointer_shape.lock().ok()?.clone();
            shape.unwrap_or_default().draw(&mut frame, at);
        }
        Some(frame)
    }

    /// To a viewer that hides the pointer, it never changes.
    fn visible_changes(&self, state: &State) -> Changes {
        Changes {
            pointer: if self.pointer_shown {
                state.changes.pointer
            } else {
                0
            },
            ..state.changes
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_millis(5);
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const WHITE: [u8; 4] = [255; 4];

    fn dot() -> PointerShape {
        PointerShape {
            width: 1,
            height: 1,
            hotspot: (0, 0),
            bgra: WHITE.to_vec(),
        }
    }

    fn no_shape() -> PointerShape {
        PointerShape {
            width: 0,
            height: 0,
            hotspot: (0, 0),
            bgra: Vec::new(),
        }
    }

    fn black_picture() -> Option<RawFrame> {
        picture(BLACK)
    }

    fn picture(colour: [u8; 4]) -> Option<RawFrame> {
        Some(RawFrame {
            width: 3,
            height: 1,
            stride: 12,
            bgra: colour.repeat(3),
        })
    }

    fn pointer(x: i32, shape: Option<PointerShape>) -> Option<PointerNews> {
        Some(PointerNews { at: (x, 0), shape })
    }

    fn view(screen: &Arc<LiveScreen>, pointer_shown: bool) -> ScreenView {
        ScreenView::new(Arc::clone(screen), pointer_shown)
    }

    /// Where the white pointer is in the viewer's next frame.
    fn seen(view: &mut ScreenView) -> Option<Vec<bool>> {
        let frame = view.next_frame(SOON)?;
        Some(frame.bgra.chunks(4).map(|pixel| pixel == WHITE).collect())
    }

    #[test]
    fn the_pointer_moves_over_a_picture_that_stands_still() {
        let screen = Arc::default();
        let mut viewer = view(&screen, true);
        assert_eq!(seen(&mut viewer), None);
        screen.update(pointer(0, Some(dot())), None);
        assert_eq!(seen(&mut viewer), None, "there is no picture yet");
        screen.update(pointer(0, None), black_picture());
        assert_eq!(seen(&mut viewer), Some(vec![true, false, false]));
        assert_eq!(seen(&mut viewer), None, "nothing changed");
        screen.update(pointer(2, None), None);
        assert_eq!(seen(&mut viewer), Some(vec![false, false, true]));
        screen.update(None, None);
        assert_eq!(seen(&mut viewer), Some(vec![false; 3]), "on another screen");
    }

    #[test]
    fn a_hidden_pointer_is_not_drawn_and_its_moves_are_no_news() {
        let screen = Arc::default();
        let mut viewer = view(&screen, false);
        screen.update(pointer(0, Some(dot())), black_picture());
        assert_eq!(seen(&mut viewer), Some(vec![false; 3]));
        screen.update(pointer(1, None), None);
        assert_eq!(seen(&mut viewer), None);
        viewer.pointer_shown = true;
        assert_eq!(seen(&mut viewer), Some(vec![false, true, false]));
        viewer.pointer_shown = false;
        assert_eq!(seen(&mut viewer), Some(vec![false; 3]));
    }

    #[test]
    fn a_later_viewer_sees_the_screen_at_once_and_chooses_for_itself() {
        let screen = Arc::default();
        let mut first = view(&screen, true);
        screen.update(pointer(1, Some(dot())), black_picture());
        assert!(seen(&mut first).is_some());

        let mut second = view(&screen, true);
        assert_eq!(seen(&mut second), Some(vec![false, true, false]));
        second.pointer_shown = false;
        assert_eq!(seen(&mut second), Some(vec![false; 3]));
        assert_eq!(seen(&mut first), None, "nothing changed for the first");
    }

    #[test]
    fn a_new_stream_starts_without_the_old_picture_but_with_the_old_shape() {
        let screen = Arc::<LiveScreen>::default();
        screen.update(pointer(0, Some(dot())), black_picture());
        screen.start_over();
        let mut viewer = view(&screen, true);
        assert_eq!(seen(&mut viewer), None);
        screen.update(pointer(2, None), black_picture());
        assert_eq!(seen(&mut viewer), Some(vec![false, false, true]));
    }

    #[test]
    fn a_shape_that_was_sent_to_one_screen_counts_on_the_others() {
        let shape = LastShape::default();
        let left = LiveScreen::new(Arc::clone(&shape));
        let right = Arc::new(LiveScreen::new(shape));
        left.update(pointer(0, Some(dot())), black_picture());
        right.update(pointer(2, None), black_picture());
        let mut viewer = view(&right, true);
        assert_eq!(seen(&mut viewer), Some(vec![false, false, true]));
    }

    #[test]
    fn an_app_can_hide_the_pointer_but_an_empty_first_shape_is_not_believed() {
        let screen = Arc::default();
        let mut viewer = view(&screen, true);
        screen.update(pointer(0, Some(no_shape())), picture(WHITE));
        let tip_of_the_arrow = Some(vec![false, true, true]);
        assert_eq!(seen(&mut viewer), tip_of_the_arrow);

        screen.update(pointer(0, Some(dot())), black_picture());
        assert_eq!(seen(&mut viewer), Some(vec![true, false, false]));
        screen.update(pointer(0, Some(no_shape())), None);
        assert_eq!(seen(&mut viewer), Some(vec![false; 3]));
    }
}
