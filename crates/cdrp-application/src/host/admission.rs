//! Host side of the handshake: decides whether a viewer may start a session.

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cdrp_domain::{
    AuthMethod, CloseReason, DeviceInfo, DeviceName, PROTOCOL_VERSION, Permission, PermissionSet,
    TrustedDevice,
};
use cdrp_protocol::convert::{
    auth_method_from_wire, close_reason_to_wire, platform_from_wire, platform_to_wire,
};
use cdrp_protocol::pb;
use cdrp_protocol::pb::control_message::Body;
use cdrp_security::{PakeRole, PakeSession, PasswordVerifier};
use uuid::Uuid;

use super::visit::Visit;
use super::{HostContext, HostPolicy};
use crate::control::{ControlReader, ControlWriter};
use crate::ports::{AuditEvent, ConsentDecision, ConsentRequest, HostEvent, PeerConnection};

const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
const PAKE_TIMEOUT: Duration = Duration::from_secs(30);
const CONSENT_TIMEOUT: Duration = Duration::from_secs(60);

/// Why a viewer may come in. See [`HostContext::check_still_welcome`].
pub(super) enum Entry {
    TrustedDevice,
    /// The password that the viewer proved to know.
    Password(Arc<PasswordVerifier>),
    /// The person here said yes.
    Allowed,
}

impl Entry {
    pub(super) const fn method(&self) -> AuthMethod {
        match self {
            Self::TrustedDevice => AuthMethod::TrustedDevice,
            Self::Password(_) => AuthMethod::Password,
            Self::Allowed => AuthMethod::Attended,
        }
    }
}

pub(super) struct Admission {
    pub viewer: DeviceInfo,
    pub entry: Entry,
    pub permissions: PermissionSet,
    /// What the viewer can do with copied files.
    pub copied_files: pb::CopiedFilesSupport,
    pub requested: PermissionSet,
}

struct Hello {
    viewer: DeviceInfo,
    method: AuthMethod,
    requested: PermissionSet,
    version: u32,
    copied_files: pb::CopiedFilesSupport,
}

pub(super) async fn admit(
    visit: &Visit,
    reader: &mut ControlReader,
    writer: &mut ControlWriter,
) -> Result<Admission, CloseReason> {
    let (context, connection) = (visit.context.as_ref(), visit.connection.as_ref());
    let hello = read_hello(connection, reader).await?;
    let policy = context.policy();
    let trusted = context.deps.trust.find(&hello.viewer.fingerprint);
    let password = policy
        .unattended_password
        .clone()
        .filter(|_| hello.method == AuthMethod::Password && trusted.is_none());

    send_hello_ack(writer, &policy, password.as_deref(), trusted.is_some()).await?;

    if hello.version != PROTOCOL_VERSION {
        return deny(writer, CloseReason::VersionMismatch, 0).await;
    }
    let ip = connection.peer_address().ip();
    if let Some(wait) = context.throttle_retry_after(&ip) {
        let seconds = u32::try_from(wait.as_secs().max(1)).unwrap_or(u32::MAX);
        return deny(writer, CloseReason::TooManyAttempts, seconds).await;
    }

    let tried_to_prove = match hello.method {
        AuthMethod::Password => password.is_some(),
        AuthMethod::TrustedDevice => true,
        // Whoever only asks claims nothing. The apps ask first and take a password afterwards.
        AuthMethod::Attended => false,
    };
    let outcome = match (trusted, hello.method) {
        (Some(device), _) => Ok((Entry::TrustedDevice, device.permissions)),
        (None, AuthMethod::Password) => match password {
            Some(verifier) => password_login(context, connection, reader, writer, &verifier)
                .await
                .map(|()| (Entry::Password(verifier), policy.unattended_permissions)),
            None => Err(CloseReason::AuthenticationFailed),
        },
        (None, AuthMethod::Attended) if policy.allow_attended => {
            attended_login(visit, &hello).await
        }
        _ => Err(CloseReason::AuthenticationFailed),
    };

    match outcome {
        Ok((entry, granted)) => {
            // Nobody has to choose a screen for somebody who may not come in any more.
            if let Err(reason) = context.check_still_welcome(&hello.viewer, &entry) {
                return deny(writer, reason, 0).await;
            }
            // Read again: a setting can change while the person here thinks about the answer.
            let cap = context.permission_cap();
            let permissions = granted
                .intersect(cap)
                .intersect(hello.requested)
                .with(Permission::ViewScreen);
            let result = pb::AuthResult {
                granted: true,
                permissions: permissions.bits(),
                reason: 0,
                retry_after_secs: 0,
            };
            writer
                .send(Body::AuthResult(result))
                .await
                .map_err(|e| e.close_reason())?;
            Ok(Admission {
                viewer: hello.viewer,
                entry,
                permissions,
                copied_files: hello.copied_files,
                requested: hello.requested,
            })
        }
        Err(reason) => {
            match reason {
                CloseReason::AuthenticationFailed if tried_to_prove => {
                    context.record_auth_failure(connection, hello.method);
                }
                // Repeated declined or ignored prompts are throttled like wrong passwords.
                CloseReason::ConsentDenied | CloseReason::ConsentTimedOut => {
                    context.record_declined(connection);
                }
                _ => {}
            }
            deny(writer, reason, 0).await
        }
    }
}

async fn read_hello(
    connection: &dyn PeerConnection,
    reader: &mut ControlReader,
) -> Result<Hello, CloseReason> {
    let body = reader
        .expect("hello", HELLO_TIMEOUT)
        .await
        .map_err(|e| e.close_reason())?;
    let Body::Hello(hello) = body else {
        return Err(CloseReason::ProtocolViolation);
    };
    let method =
        auth_method_from_wire(hello.auth_method()).map_err(|_| CloseReason::ProtocolViolation)?;
    let viewer = DeviceInfo {
        fingerprint: connection.peer_fingerprint(),
        name: DeviceName::sanitize_or_default(&hello.device_name),
        platform: platform_from_wire(hello.platform()),
    };
    Ok(Hello {
        viewer,
        method,
        requested: PermissionSet::from_bits_truncate(hello.requested_permissions)
            .with(Permission::ViewScreen),
        version: hello.protocol_version,
        copied_files: hello.copied_files.unwrap_or_default(),
    })
}

async fn send_hello_ack(
    writer: &mut ControlWriter,
    policy: &HostPolicy,
    password: Option<&PasswordVerifier>,
    viewer_trusted: bool,
) -> Result<(), CloseReason> {
    let password_params = password.map(|verifier| {
        let settings = verifier.settings();
        pb::Argon2Params {
            salt: settings.salt.clone(),
            memory_kib: settings.memory_kib,
            iterations: settings.iterations,
            parallelism: settings.parallelism,
        }
    });
    let ack = pb::HelloAck {
        protocol_version: PROTOCOL_VERSION,
        device_name: policy.device_name.as_str().to_owned(),
        platform: platform_to_wire(cdrp_domain::Platform::current()).into(),
        password_params,
        viewer_trusted,
        ways_in: Some(pb::WaysIn {
            password: policy.unattended_password.is_some(),
            asking: policy.allow_attended,
        }),
    };
    writer
        .send(Body::HelloAck(ack))
        .await
        .map_err(|e| e.close_reason())
}

async fn password_login(
    context: &HostContext,
    connection: &dyn PeerConnection,
    reader: &mut ControlReader,
    writer: &mut ControlWriter,
    verifier: &PasswordVerifier,
) -> Result<(), CloseReason> {
    let violation = |_| CloseReason::ProtocolViolation;
    let Body::Pake(viewer_message) = reader
        .expect("pake", PAKE_TIMEOUT)
        .await
        .map_err(violation)?
    else {
        return Err(CloseReason::ProtocolViolation);
    };
    let (session, outbound) = PakeSession::start(PakeRole::Host, verifier.pake_secret());
    writer
        .send(Body::Pake(pb::PakeMessage { payload: outbound }))
        .await
        .map_err(|e| e.close_reason())?;
    let key = session
        .finish(&viewer_message.payload)
        .map_err(|_| CloseReason::AuthenticationFailed)?;

    let Body::PakeConfirm(confirm) = reader
        .expect("pake confirm", PAKE_TIMEOUT)
        .await
        .map_err(violation)?
    else {
        return Err(CloseReason::ProtocolViolation);
    };
    let binding = connection
        .channel_binding()
        .map_err(|_| CloseReason::ProtocolViolation)?;
    key.verify_peer(&binding, &confirm.mac)
        .map_err(|_| CloseReason::AuthenticationFailed)?;

    context.record_auth_success(connection);
    writer
        .send(Body::PakeConfirm(pb::PakeConfirm {
            mac: key.confirmation(&binding),
        }))
        .await
        .map_err(|e| e.close_reason())
}

async fn attended_login(
    visit: &Visit,
    hello: &Hello,
) -> Result<(Entry, PermissionSet), CloseReason> {
    let (context, connection) = (visit.context.as_ref(), visit.connection.as_ref());
    // One question at a time, so that they cannot pile up on the screen.
    let Ok(_prompt) = context.consent_prompt.try_lock() else {
        return Err(CloseReason::Busy);
    };
    let short_auth_code = connection
        .short_auth_code()
        .map_err(|_| CloseReason::ProtocolViolation)?;
    let request = ConsentRequest {
        id: Uuid::new_v4().to_string(),
        viewer: hello.viewer.clone(),
        address: connection.peer_address(),
        requested: hello.requested,
        most: context.permission_cap(),
        short_auth_code,
    };
    let id = request.id.clone();
    let consent = &context.deps.consent;
    let answered = tokio::select! {
        answered = tokio::time::timeout(CONSENT_TIMEOUT, consent.ask(request)) => {
            answered.map_err(|_| CloseReason::ConsentTimedOut)
        }
        () = connection.closed() => Err(CloseReason::ViewerDisconnected),
        () = context.asking_switched_off() => Err(CloseReason::AuthenticationFailed),
        () = visit.closing.cancelled() => Err(CloseReason::ConsentDenied),
    };
    let decision = match answered {
        Ok(decision) => decision,
        Err(reason) => {
            // Nobody waits for this answer any more: take the question off the screen.
            consent.dismiss(&id);
            return Err(reason);
        }
    };
    match decision {
        ConsentDecision::Deny => Err(CloseReason::ConsentDenied),
        ConsentDecision::Accept {
            permissions,
            trust_device,
        } => {
            // The answer and the change can come at the same moment.
            if visit.closing.is_cancelled() {
                return Err(CloseReason::ConsentDenied);
            }
            if !context.policy().allow_attended {
                return Err(CloseReason::AuthenticationFailed);
            }
            if trust_device {
                enroll(
                    context,
                    &hello.viewer,
                    permissions.intersect(hello.requested),
                );
            }
            Ok((Entry::Allowed, permissions))
        }
    }
}

fn enroll(context: &HostContext, viewer: &DeviceInfo, permissions: PermissionSet) {
    let device = TrustedDevice {
        device: viewer.clone(),
        permissions,
        added_at_unix: unix_now(),
        last_seen_unix: Some(unix_now()),
    };
    match context.deps.trust.add(device) {
        Ok(()) => context.deps.audit.record(AuditEvent::DeviceTrusted {
            device: viewer.fingerprint,
            name: viewer.name.to_string(),
        }),
        Err(error) => tracing::warn!(%error, "could not save trusted device"),
    }
}

async fn deny<T>(
    writer: &mut ControlWriter,
    reason: CloseReason,
    retry_after_secs: u32,
) -> Result<T, CloseReason> {
    let result = pb::AuthResult {
        granted: false,
        permissions: 0,
        reason: close_reason_to_wire(reason).into(),
        retry_after_secs,
    };
    let _ = writer.send(Body::AuthResult(result)).await;
    Err(reason)
}

pub(crate) fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl HostContext {
    /// Signing in takes a while, longest when a screen has to be chosen. Meanwhile the device can
    /// be removed from the list, or the password changed. Then the reason to let it in is gone.
    pub(super) fn check_still_welcome(
        &self,
        viewer: &DeviceInfo,
        entry: &Entry,
    ) -> Result<(), CloseReason> {
        match entry {
            Entry::TrustedDevice if self.deps.trust.find(&viewer.fingerprint).is_none() => {
                Err(CloseReason::DeviceRevoked)
            }
            Entry::Password(proved) if !self.has_password(proved) => {
                Err(CloseReason::AuthenticationFailed)
            }
            _ => Ok(()),
        }
    }

    fn has_password(&self, password: &PasswordVerifier) -> bool {
        let policy = self.policy.borrow();
        let current = policy.unattended_password.as_ref();
        current.is_some_and(|current| current.is_same_as(password))
    }

    /// Ends when the person here is not asked any more.
    async fn asking_switched_off(&self) {
        let mut policy = self.policy.subscribe();
        // Never an error: this context holds the sender.
        let _ = policy.wait_for(|policy| !policy.allow_attended).await;
    }

    fn throttle_retry_after(&self, ip: &std::net::IpAddr) -> Option<Duration> {
        self.throttle
            .lock()
            .ok()
            .and_then(|throttle| throttle.retry_after(ip, Instant::now()))
    }

    fn record_auth_failure(&self, connection: &dyn PeerConnection, method: AuthMethod) {
        let address = connection.peer_address();
        if let Ok(mut throttle) = self.throttle.lock() {
            throttle.record_failure(address.ip(), Instant::now());
        }
        self.deps.audit.record(AuditEvent::AuthenticationFailed {
            address: address.to_string(),
            method,
        });
        self.deps
            .observer
            .on_host_event(HostEvent::AuthenticationFailed { address });
    }

    fn record_declined(&self, connection: &dyn PeerConnection) {
        if let Ok(mut throttle) = self.throttle.lock() {
            throttle.record_failure(connection.peer_address().ip(), Instant::now());
        }
    }

    fn record_auth_success(&self, connection: &dyn PeerConnection) {
        if let Ok(mut throttle) = self.throttle.lock() {
            throttle.record_success(&connection.peer_address().ip());
        }
    }
}
