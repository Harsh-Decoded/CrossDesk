//! Viewer side of the handshake.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use cdrp_domain::{
    AuthMethod, CloseReason, DeviceFingerprint, DeviceInfo, DeviceName, MonitorInfo,
    PROTOCOL_VERSION, Permission, PermissionSet, Platform, SessionId,
};
use cdrp_protocol::StreamKind;
use cdrp_protocol::convert::{
    auth_method_to_wire, close_reason_from_wire, monitor_from_wire, platform_from_wire,
    platform_to_wire,
};
use cdrp_protocol::pb;
use cdrp_protocol::pb::control_message::Body;
use cdrp_security::{Argon2Settings, PakeRole, PakeSession, derive_pake_secret};
use thiserror::Error;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::control::{ControlReader, ControlWriter};
use crate::error::SessionError;
use crate::ports::{PeerConnection, TransportError, ViewerEvent, ViewerObserver};

const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
const AUTH_TIMEOUT: Duration = Duration::from_secs(30);
const APPROVAL_TIMEOUT: Duration = Duration::from_secs(90);

/// How the viewer wants to log in.
#[derive(Clone)]
pub enum ViewerCredentials {
    /// Ask the person at the host to accept.
    Attended,
    /// Unattended access with the host's password.
    Password(Zeroizing<String>),
    /// This device was enrolled by the host owner earlier.
    TrustedDevice,
}

impl std::fmt::Debug for ViewerCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Self::Attended => "Attended",
            Self::Password(_) => "Password(***)",
            Self::TrustedDevice => "TrustedDevice",
        };
        f.write_str(name)
    }
}

impl ViewerCredentials {
    fn method(&self) -> AuthMethod {
        match self {
            Self::Attended => AuthMethod::Attended,
            Self::Password(_) => AuthMethod::Password,
            Self::TrustedDevice => AuthMethod::TrustedDevice,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConnectRequest {
    pub address: SocketAddr,
    /// Fingerprint saved from an earlier session. A different key aborts the connection.
    pub expected_host: Option<DeviceFingerprint>,
    pub credentials: ViewerCredentials,
    pub requested_permissions: PermissionSet,
}

#[derive(Debug, Error)]
pub enum ConnectError {
    #[error("could not reach the host: {0}")]
    Unreachable(TransportError),
    #[error("the host's identity changed (expected {expected}, got {actual}); refusing to connect")]
    HostIdentityChanged {
        expected: cdrp_domain::DeviceId,
        actual: cdrp_domain::DeviceId,
    },
    #[error("the host proved a different password; possible impersonation")]
    HostNotVerified,
    #[error("{}", reason.describe())]
    Rejected {
        reason: CloseReason,
        retry_after_secs: u32,
    },
    /// A password was typed, but none is set there.
    #[error("the host has no password")]
    NoPassword,
    /// No password is set there, and nobody is asked either.
    #[error("the host lets nobody new in")]
    NoWayIn,
    #[error(transparent)]
    Session(#[from] SessionError),
    #[error("connecting was cancelled")]
    Cancelled,
}

impl From<TransportError> for ConnectError {
    fn from(error: TransportError) -> Self {
        match error {
            TransportError::Busy => Self::rejected(CloseReason::Busy),
            other => Self::Unreachable(other),
        }
    }
}

impl ConnectError {
    const fn rejected(reason: CloseReason) -> Self {
        Self::Rejected {
            reason,
            retry_after_secs: 0,
        }
    }

    /// A host that takes nobody more closes the connection without a message. The reason is then
    /// only in the way it was closed.
    fn or_why_it_was_closed(self, connection: &dyn PeerConnection) -> Self {
        if !matches!(self, Self::Unreachable(_) | Self::Session(_)) {
            return self;
        }
        match connection.closed_by_peer() {
            // What versions before 1.4.0 say when too many people are connected.
            Some(CloseReason::HostDisconnected) => Self::rejected(CloseReason::Busy),
            Some(reason) => Self::rejected(reason),
            None => self,
        }
    }
}

/// What this device tells the host about itself.
pub(crate) struct AboutMe {
    pub device_name: DeviceName,
    pub copied_files: pb::CopiedFilesSupport,
}

pub(crate) struct Established {
    pub host: DeviceInfo,
    pub session_id: SessionId,
    pub monitors: Vec<MonitorInfo>,
    pub active_monitor: u32,
    pub can_hide_pointer: bool,
    pub permissions: PermissionSet,
    /// What the host can do with copied files. Older ones do not tell.
    pub copied_files: Option<pb::CopiedFilesSupport>,
    pub reader: ControlReader,
    pub writer: ControlWriter,
}

pub(crate) async fn handshake(
    connection: &Arc<dyn PeerConnection>,
    request: &ConnectRequest,
    me: &AboutMe,
    observer: &dyn ViewerObserver,
) -> Result<Established, ConnectError> {
    sign_in(connection, request, me, observer)
        .await
        .map_err(|error| error.or_why_it_was_closed(connection.as_ref()))
}

async fn sign_in(
    connection: &Arc<dyn PeerConnection>,
    request: &ConnectRequest,
    me: &AboutMe,
    observer: &dyn ViewerObserver,
) -> Result<Established, ConnectError> {
    if let Some(expected) = request.expected_host {
        let actual = connection.peer_fingerprint();
        if actual != expected {
            return Err(ConnectError::HostIdentityChanged {
                expected: expected.device_id(),
                actual: actual.device_id(),
            });
        }
    }

    let opening = connection.open_bidirectional(StreamKind::Control);
    let (send, recv) = tokio::time::timeout(HELLO_TIMEOUT, opening)
        .await
        .map_err(|_| SessionError::Timeout("control stream"))??;
    let mut reader = ControlReader::new(recv);
    let mut writer = ControlWriter::new(send);

    let hello = pb::Hello {
        protocol_version: PROTOCOL_VERSION,
        device_name: me.device_name.as_str().to_owned(),
        platform: platform_to_wire(Platform::current()).into(),
        auth_method: auth_method_to_wire(request.credentials.method()).into(),
        requested_permissions: request
            .requested_permissions
            .with(Permission::ViewScreen)
            .bits(),
        copied_files: Some(me.copied_files),
    };
    writer.send(Body::Hello(hello)).await?;

    let Body::HelloAck(ack) = reader.expect("hello ack", HELLO_TIMEOUT).await? else {
        return Err(SessionError::Protocol("expected HelloAck").into());
    };
    let host = DeviceInfo {
        fingerprint: connection.peer_fingerprint(),
        name: DeviceName::sanitize_or_default(&ack.device_name),
        platform: platform_from_wire(ack.platform()),
    };

    let mut result_timeout = AUTH_TIMEOUT;
    if !ack.viewer_trusted {
        match (&request.credentials, &ack.password_params) {
            (ViewerCredentials::Password(password), Some(params)) => {
                let early =
                    password_login(connection, &mut reader, &mut writer, password, params).await?;
                if let Some(result) = early {
                    return Err(refusal(&result, &request.credentials, &ack));
                }
            }
            (ViewerCredentials::Attended, _) if asks_someone(&ack) => {
                observer.on_viewer_event(ViewerEvent::AwaitingApproval {
                    short_auth_code: connection.short_auth_code()?,
                    has_password: has_password(&ack),
                });
                result_timeout = APPROVAL_TIMEOUT;
            }
            _ => {}
        }
    }

    let Body::AuthResult(result) = reader.expect("auth result", result_timeout).await? else {
        return Err(SessionError::Protocol("expected AuthResult").into());
    };
    if !result.granted {
        return Err(refusal(&result, &request.credentials, &ack));
    }

    // The host may still be asking its user which screen to share (Wayland). If that takes
    // longer, the viewer gives up and the host closes the question when the connection ends.
    let started = match reader.expect("session start", AUTH_TIMEOUT).await? {
        Body::SessionStarted(started) => started,
        // The host could not share its screen, or its user chose not to.
        Body::Goodbye(goodbye) => {
            return Err(ConnectError::rejected(close_reason_from_wire(
                goodbye.reason(),
            )));
        }
        _ => return Err(SessionError::Protocol("expected SessionStarted").into()),
    };
    let session_id = Uuid::from_slice(&started.session_id)
        .map(SessionId::from_uuid)
        .map_err(|_| SessionError::Protocol("bad session id"))?;
    Ok(Established {
        host,
        session_id,
        monitors: started
            .monitors
            .into_iter()
            .map(monitor_from_wire)
            .collect(),
        active_monitor: started.active_monitor,
        can_hide_pointer: started.can_hide_pointer,
        permissions: PermissionSet::from_bits_truncate(started.permissions),
        copied_files: started.copied_files,
        reader,
        writer,
    })
}

/// Whether the host asks its user about a new device. An older host does not tell; most of them do.
fn asks_someone(ack: &pb::HelloAck) -> bool {
    ack.ways_in.as_ref().is_none_or(|ways| ways.asking)
}

/// Whether the host has a password. An older host does not tell; many of them do.
fn has_password(ack: &pb::HelloAck) -> bool {
    ack.ways_in.as_ref().is_none_or(|ways| ways.password)
}

/// Why this device may not come in. The host gives one reason for everything that did not prove
/// enough, so that it tells no secret. What it said about its ways in tells more.
fn refusal(
    result: &pb::AuthResult,
    credentials: &ViewerCredentials,
    ack: &pb::HelloAck,
) -> ConnectError {
    let reason = close_reason_from_wire(result.reason());
    let without_password = match credentials {
        // Every host answers a typed password with the settings to check it, if it has one.
        ViewerCredentials::Password(_) => ack.password_params.is_none(),
        ViewerCredentials::Attended => !has_password(ack),
        ViewerCredentials::TrustedDevice => false,
    };
    if reason != CloseReason::AuthenticationFailed || !without_password {
        return ConnectError::Rejected {
            reason,
            retry_after_secs: result.retry_after_secs,
        };
    }
    match credentials {
        ViewerCredentials::Password(_) if asks_someone(ack) => ConnectError::NoPassword,
        _ => ConnectError::NoWayIn,
    }
}

/// Runs SPAKE2. Returns `Some(result)` if the host refused early.
async fn password_login(
    connection: &Arc<dyn PeerConnection>,
    reader: &mut ControlReader,
    writer: &mut ControlWriter,
    password: &Zeroizing<String>,
    params: &pb::Argon2Params,
) -> Result<Option<pb::AuthResult>, ConnectError> {
    let settings = Argon2Settings {
        salt: params.salt.clone(),
        memory_kib: params.memory_kib,
        iterations: params.iterations,
        parallelism: params.parallelism,
    };
    let password = password.clone();
    let secret = tokio::task::spawn_blocking(move || derive_pake_secret(&password, &settings))
        .await
        .map_err(|_| SessionError::Protocol("password hashing task failed"))?
        .map_err(|_| SessionError::Protocol("host sent unsafe password settings"))?;

    let (session, outbound) = PakeSession::start(PakeRole::Viewer, secret.as_ref());
    writer
        .send(Body::Pake(pb::PakeMessage { payload: outbound }))
        .await?;
    let host_message = match reader.expect("pake", AUTH_TIMEOUT).await? {
        Body::Pake(message) => message,
        Body::AuthResult(result) => return Ok(Some(result)),
        _ => return Err(SessionError::Protocol("expected Pake").into()),
    };
    let key = session
        .finish(&host_message.payload)
        .map_err(|_| SessionError::Protocol("bad SPAKE2 message"))?;
    let binding = connection.channel_binding()?;
    writer
        .send(Body::PakeConfirm(pb::PakeConfirm {
            mac: key.confirmation(&binding),
        }))
        .await?;

    match reader.expect("pake confirm", AUTH_TIMEOUT).await? {
        Body::PakeConfirm(confirm) => {
            key.verify_peer(&binding, &confirm.mac)
                .map_err(|_| ConnectError::HostNotVerified)?;
            Ok(None)
        }
        Body::AuthResult(result) => Ok(Some(result)),
        _ => Err(SessionError::Protocol("expected PakeConfirm").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused_by_a_host_before_1_4_0(
        credentials: ViewerCredentials,
        has_password: bool,
        reason: pb::CloseReason,
    ) -> ConnectError {
        let result = pb::AuthResult {
            reason: reason.into(),
            ..pb::AuthResult::default()
        };
        let ack = pb::HelloAck {
            password_params: has_password.then(pb::Argon2Params::default),
            ..pb::HelloAck::default()
        };
        refusal(&result, &credentials, &ack)
    }

    fn typed() -> ViewerCredentials {
        ViewerCredentials::Password(Zeroizing::new("some password".to_owned()))
    }

    #[test]
    fn an_old_host_without_a_password_is_understood_too() {
        let failed = pb::CloseReason::AuthenticationFailed;
        let refused = refused_by_a_host_before_1_4_0;
        assert!(matches!(
            refused(typed(), false, failed),
            ConnectError::NoPassword
        ));
        assert!(matches!(
            refused(typed(), true, failed),
            ConnectError::Rejected { .. }
        ));
        // It does not tell whether there is a password, so the person may type one.
        assert!(matches!(
            refused(ViewerCredentials::Attended, false, failed),
            ConnectError::Rejected { .. }
        ));
    }

    #[test]
    fn other_reasons_are_kept_also_without_a_password() {
        let error =
            refused_by_a_host_before_1_4_0(typed(), false, pb::CloseReason::TooManyAttempts);
        assert!(matches!(
            error,
            ConnectError::Rejected {
                reason: CloseReason::TooManyAttempts,
                ..
            }
        ));
    }
}
