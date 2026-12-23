//! The message in the middle of the screen before and after a session: what happens, and one next
//! step.

use cdrp_application::SessionError;
use cdrp_application::viewer::ConnectError;
use cdrp_domain::CloseReason;
use serde::Serialize;

use crate::time::long_duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NoteKind {
    Connecting,
    /// This device cannot turn the video of the other one into a picture.
    NoDecoder,
    /// Someone at the other device is being asked.
    Waiting,
    NoAnswer,
    Declined,
    /// Nobody is asked there, and no password was typed yet.
    NeedsPassword,
    WrongPassword,
    /// A password was typed, but none is set there.
    NoPassword,
    /// No password is set there, and nobody is asked.
    NoWayIn,
    TooManyTries,
    /// It cannot ask about this device now, or takes nobody more.
    Busy,
    Unreachable,
    NoScreen,
    Version,
    /// This device is no longer let in without asking.
    Removed,
    /// Another device answers at the address of a saved one.
    Different,
    /// The other device does not know the password that was typed.
    NotProven,
    Failed,
    EndedHere,
    EndedThere,
    Lost,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub kind: NoteKind,
    pub title: String,
    pub text: String,
    /// Something is going on: show a moving bar.
    pub busy: bool,
    /// "418 902": both people must see the same code.
    pub code: Option<String>,
    /// What the code is for.
    pub code_hint: String,
    /// Ask for the password, with these words above the field.
    pub password: Option<String>,
    /// The strong button. Without one, the button beside the password is the strong one.
    pub again: Option<String>,
    /// The quiet button.
    pub close: String,
    /// Offer to forget the device.
    pub can_forget: bool,
    /// The right device answered, so its picture has the brand colour. Otherwise it is grey.
    pub is_there: bool,
}

/// The names that a note mentions.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NoteNames<'a> {
    pub device: &'a str,
    pub company: &'a str,
    /// "computer" or "phone"
    pub here: &'a str,
}

impl NoteKind {
    /// Why connecting failed, or `None` if the person at this device cancelled it.
    pub fn of_connect_error(error: &ConnectError, typed_password: bool) -> Option<Self> {
        Some(match error {
            ConnectError::Cancelled => return None,
            ConnectError::Unreachable(_) => Self::Unreachable,
            ConnectError::HostIdentityChanged { .. } => Self::Different,
            ConnectError::HostNotVerified => Self::NotProven,
            ConnectError::NoPassword => Self::NoPassword,
            ConnectError::NoWayIn => Self::NoWayIn,
            ConnectError::Rejected {
                reason: CloseReason::AuthenticationFailed,
                ..
            } if !typed_password => Self::NeedsPassword,
            ConnectError::Rejected { reason, .. } => Self::of_end(*reason),
            ConnectError::Session(SessionError::Closed(reason)) => Self::of_end(*reason),
            ConnectError::Session(
                SessionError::Transport(_) | SessionError::Timeout(_) | SessionError::Frame(_),
            ) => Self::Unreachable,
            ConnectError::Session(_) => Self::Failed,
        })
    }

    /// Why a session ended, seen from the device that was connecting to the other one.
    pub const fn of_end(reason: CloseReason) -> Self {
        match reason {
            CloseReason::ViewerDisconnected => Self::EndedHere,
            CloseReason::HostDisconnected => Self::EndedThere,
            CloseReason::AuthenticationFailed => Self::WrongPassword,
            CloseReason::ConsentDenied => Self::Declined,
            CloseReason::ConsentTimedOut => Self::NoAnswer,
            CloseReason::DeviceRevoked => Self::Removed,
            CloseReason::ProtocolViolation => Self::Failed,
            CloseReason::VersionMismatch => Self::Version,
            CloseReason::NetworkLost => Self::Lost,
            CloseReason::TooManyAttempts => Self::TooManyTries,
            CloseReason::ScreenUnavailable => Self::NoScreen,
            CloseReason::Busy => Self::Busy,
        }
    }

    /// `connected_seconds` is how long the session lasted, if there was one.
    pub(crate) fn note(self, names: NoteNames<'_>, connected_seconds: Option<u64>) -> Note {
        let NoteNames {
            device: name,
            company,
            here,
        } = names;
        let length = connected_seconds.map(long_duration);
        let say = |title: String, text: String| Note {
            kind: self,
            title,
            text,
            busy: false,
            code: None,
            code_hint: String::new(),
            password: None,
            again: None,
            close: "Close".to_owned(),
            can_forget: false,
            is_there: true,
        };
        let some = |text: &str| Some(text.to_owned());
        match self {
            Self::Connecting => Note {
                busy: true,
                close: "Cancel".to_owned(),
                ..say(
                    format!("Connecting to {name}"),
                    "Finding it and checking that it is the right device.".to_owned(),
                )
            },
            Self::NoDecoder => Note {
                again: some("Try again"),
                is_there: false,
                ..say(
                    "The picture cannot be shown".to_owned(),
                    format!(
                        "The video part of {company} is missing on this {here}. Connect it to the \
                         internet once, then try again."
                    ),
                )
            },
            Self::Waiting => Note {
                code_hint: if here == "phone" {
                    // One line on a narrow page.
                    "They must see this same code"
                } else {
                    "They must see this same code on their screen"
                }
                .to_owned(),
                password: some("Or type its password"),
                close: "Cancel".to_owned(),
                ..say(
                    format!("Waiting for someone at {name}"),
                    "They were asked to let you in.".to_owned(),
                )
            },
            Self::NoAnswer => Note {
                password: some("Or type its password"),
                again: some("Ask again"),
                ..say(
                    "Nobody answered".to_owned(),
                    format!("Nobody at {name} allowed it within a minute."),
                )
            },
            Self::Declined => Note {
                again: some("Ask again"),
                ..say(
                    "They said no".to_owned(),
                    format!("Someone at {name} declined the request."),
                )
            },
            Self::NeedsPassword => Note {
                password: some("Password"),
                ..say(
                    format!("{name} needs its password"),
                    "Nobody is asked there. Only the password lets you in.".to_owned(),
                )
            },
            Self::WrongPassword => Note {
                password: some("Password"),
                ..say(
                    "That is not the password".to_owned(),
                    "Check it and type it again.".to_owned(),
                )
            },
            Self::NoPassword => Note {
                again: some("Ask to connect"),
                ..say(
                    format!("{name} has no password"),
                    "Someone there has to let you in.".to_owned(),
                )
            },
            Self::NoWayIn => Note {
                again: some("Try again"),
                ..say(
                    format!("{name} lets nobody new in"),
                    "It has no password, and nobody is asked there. Someone there has to change \
                     who can connect."
                        .to_owned(),
                )
            },
            Self::TooManyTries => Note {
                is_there: false,
                ..say(
                    "Too many wrong tries".to_owned(),
                    format!("{name} takes no more for now. Wait a few minutes, then try again."),
                )
            },
            Self::Busy => Note {
                again: some("Try again"),
                ..say(
                    format!("{name} is busy"),
                    "Someone else is asking there, or too many people are connected. Try again in \
                     a moment."
                        .to_owned(),
                )
            },
            Self::Unreachable => Note {
                again: some("Try again"),
                is_there: false,
                ..say(
                    format!("{name} cannot be reached"),
                    format!(
                        "Check that it is switched on and on the network, and that {company} runs \
                         there."
                    ),
                )
            },
            Self::NoScreen => Note {
                again: some("Try again"),
                is_there: false,
                ..say(
                    format!("{name} cannot share its screen"),
                    "Someone there has to sign in or allow screen sharing first.".to_owned(),
                )
            },
            Self::Version => Note {
                is_there: false,
                ..say(
                    "The two apps do not match".to_owned(),
                    format!("Update {company} here and on {name}, then connect again."),
                )
            },
            Self::Removed => Note {
                again: some("Ask to connect"),
                ..say(
                    format!("{name} asks again"),
                    format!("It no longer lets this {here} in without asking."),
                )
            },
            Self::Different => Note {
                can_forget: true,
                is_there: false,
                ..say(
                    format!("This may not be {name}"),
                    format!(
                        "Another device answers at its address. If {name} was set up again, forget \
                         it and connect anew. If not, do not connect."
                    ),
                )
            },
            Self::NotProven => Note {
                is_there: false,
                ..say(
                    format!("This may not be {name}"),
                    "It does not know the password you typed. Do not connect until you know why."
                        .to_owned(),
                )
            },
            Self::Failed => Note {
                again: some("Try again"),
                is_there: false,
                ..say(
                    "The connection failed".to_owned(),
                    format!(
                        "{name} sent something {company} could not read. If it happens again, \
                         update both."
                    ),
                )
            },
            Self::EndedHere => Note {
                again: some("Connect again"),
                ..say(
                    "Session ended".to_owned(),
                    match length {
                        Some(length) => format!("You were connected to {name} for {length}."),
                        None => format!("You are no longer connected to {name}."),
                    },
                )
            },
            Self::EndedThere => Note {
                again: some("Connect again"),
                ..say(
                    "Session ended".to_owned(),
                    match length {
                        Some(length) => format!("{name} ended it after {length}."),
                        None => format!("{name} ended it."),
                    },
                )
            },
            Self::Lost => Note {
                again: some("Connect again"),
                is_there: false,
                ..say(
                    "The connection was lost".to_owned(),
                    format!("The network dropped. {name} ends the session by itself."),
                )
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_application::ports::TransportError;

    const NAMES: NoteNames<'_> = NoteNames {
        device: "Front desk PC",
        company: "Oakfen Health",
        here: "computer",
    };

    fn rejected(reason: CloseReason, typed_password: bool) -> Option<NoteKind> {
        let error = ConnectError::Rejected {
            reason,
            retry_after_secs: 0,
        };
        NoteKind::of_connect_error(&error, typed_password)
    }

    #[test]
    fn the_password_is_only_called_wrong_after_one_was_typed() {
        let reason = CloseReason::AuthenticationFailed;
        assert_eq!(rejected(reason, true), Some(NoteKind::WrongPassword));
        assert_eq!(rejected(reason, false), Some(NoteKind::NeedsPassword));
    }

    #[test]
    fn a_device_without_a_password_says_what_helps() {
        let kind = |error| NoteKind::of_connect_error(&error, true);
        assert_eq!(kind(ConnectError::NoPassword), Some(NoteKind::NoPassword));
        assert_eq!(kind(ConnectError::NoWayIn), Some(NoteKind::NoWayIn));

        let note = NoteKind::NoPassword.note(NAMES, None);
        assert_eq!(note.title, "Front desk PC has no password");
        assert_eq!(note.text, "Someone there has to let you in.");
        assert_eq!(note.again.as_deref(), Some("Ask to connect"));
        assert_eq!(note.password, None);
        assert!(note.is_there);
    }

    #[test]
    fn a_connection_that_was_cancelled_needs_no_message() {
        assert_eq!(
            NoteKind::of_connect_error(&ConnectError::Cancelled, false),
            None
        );
    }

    #[test]
    fn a_device_that_does_not_answer_cannot_be_reached() {
        for error in [
            ConnectError::Unreachable(TransportError::Connect("refused".to_owned())),
            ConnectError::Session(SessionError::Timeout("hello ack")),
        ] {
            assert_eq!(
                NoteKind::of_connect_error(&error, false),
                Some(NoteKind::Unreachable)
            );
        }
    }

    #[test]
    fn a_busy_device_is_there_and_nobody_said_no() {
        assert_eq!(rejected(CloseReason::Busy, false), Some(NoteKind::Busy));
        let note = NoteKind::Busy.note(NAMES, None);
        assert_eq!(note.title, "Front desk PC is busy");
        assert_eq!(
            note.text,
            "Someone else is asking there, or too many people are connected. Try again in a moment."
        );
        assert_eq!(note.again.as_deref(), Some("Try again"));
        assert!(note.is_there);
    }

    #[test]
    fn notes_name_the_device_and_the_app() {
        let note = NoteKind::Unreachable.note(NAMES, None);
        assert_eq!(note.title, "Front desk PC cannot be reached");
        assert!(note.text.contains("Oakfen Health runs there"));
        assert_eq!(note.again.as_deref(), Some("Try again"));
    }

    #[test]
    fn a_missing_decoder_says_how_to_get_it() {
        let note = NoteKind::NoDecoder.note(NAMES, None);
        assert_eq!(note.title, "The picture cannot be shown");
        assert_eq!(
            note.text,
            "The video part of Oakfen Health is missing on this computer. Connect it to the \
             internet once, then try again."
        );
        assert_eq!(note.again.as_deref(), Some("Try again"));
        assert_eq!(note.close, "Close");
    }

    #[test]
    fn the_end_says_how_long_it_was() {
        let text = |kind: NoteKind, seconds| kind.note(NAMES, seconds).text;
        assert_eq!(
            text(NoteKind::EndedHere, Some(12 * 60)),
            "You were connected to Front desk PC for 12 minutes."
        );
        assert_eq!(
            text(NoteKind::EndedThere, Some(60)),
            "Front desk PC ended it after 1 minute."
        );
        assert_eq!(text(NoteKind::EndedThere, None), "Front desk PC ended it.");
    }

    /// DESIGN.md, rule 8: do not offer to continue with the wrong device.
    #[test]
    fn a_device_that_may_be_the_wrong_one_offers_no_way_on() {
        for kind in [NoteKind::Different, NoteKind::NotProven] {
            let note = kind.note(NAMES, None);
            assert_eq!(note.again, None);
            assert_eq!(note.password, None);
            assert!(!note.is_there);
        }
    }
}
