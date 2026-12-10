//! Authentication rules: methods and brute-force protection.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// How a viewer proves it may connect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthMethod {
    /// The viewer's key is enrolled on the host. Proven by the TLS client certificate.
    TrustedDevice,
    /// The viewer knows the host's unattended-access password. Proven with SPAKE2.
    Password,
    /// The person at the host accepts the request on screen.
    Attended,
}

impl AuthMethod {
    /// How the viewer got in, written for the person reading the activity list.
    pub const fn describe(self) -> &'static str {
        match self {
            Self::TrustedDevice => "trusted device",
            Self::Password => "with the password",
            Self::Attended => "approved on screen",
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Failures {
    count: u32,
    locked_until: Option<Instant>,
    last_failure: Instant,
}

/// Locks out a peer after repeated failed logins, with exponential backoff.
#[derive(Debug)]
pub struct AuthThrottle<K> {
    failures: HashMap<K, Failures>,
}

impl<K: Eq + Hash + Clone> Default for AuthThrottle<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Eq + Hash + Clone> AuthThrottle<K> {
    pub const FREE_ATTEMPTS: u32 = 3;
    pub const BASE_LOCKOUT: Duration = Duration::from_secs(5);
    pub const MAX_LOCKOUT: Duration = Duration::from_secs(15 * 60);
    const MAX_TRACKED_PEERS: usize = 1024;

    pub fn new() -> Self {
        Self {
            failures: HashMap::new(),
        }
    }

    /// Returns how long the peer must still wait, or `None` if it may try now.
    pub fn retry_after(&self, peer: &K, now: Instant) -> Option<Duration> {
        let locked_until = self.failures.get(peer)?.locked_until?;
        locked_until
            .checked_duration_since(now)
            .filter(|d| !d.is_zero())
    }

    pub fn record_failure(&mut self, peer: K, now: Instant) {
        self.evict_oldest_if_full(&peer);
        let entry = self.failures.entry(peer).or_insert(Failures {
            count: 0,
            locked_until: None,
            last_failure: now,
        });
        entry.count = entry.count.saturating_add(1);
        entry.last_failure = now;
        entry.locked_until = Self::lockout_for(entry.count).map(|lockout| now + lockout);
    }

    pub fn record_success(&mut self, peer: &K) {
        self.failures.remove(peer);
    }

    fn lockout_for(failures: u32) -> Option<Duration> {
        let over = failures.checked_sub(Self::FREE_ATTEMPTS)?;
        let factor = 1u32.checked_shl(over).unwrap_or(u32::MAX);
        Some(
            Self::BASE_LOCKOUT
                .saturating_mul(factor)
                .min(Self::MAX_LOCKOUT),
        )
    }

    fn evict_oldest_if_full(&mut self, incoming: &K) {
        if self.failures.len() < Self::MAX_TRACKED_PEERS || self.failures.contains_key(incoming) {
            return;
        }
        let oldest = self
            .failures
            .iter()
            .min_by_key(|(_, failures)| failures.last_failure)
            .map(|(key, _)| key.clone());
        if let Some(key) = oldest {
            self.failures.remove(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Throttle = AuthThrottle<&'static str>;

    #[test]
    fn first_attempts_are_free() {
        let mut throttle = Throttle::new();
        let now = Instant::now();
        for _ in 0..2 {
            throttle.record_failure("peer", now);
        }
        assert_eq!(throttle.retry_after(&"peer", now), None);
    }

    #[test]
    fn lockout_starts_after_free_attempts() {
        let mut throttle = Throttle::new();
        let now = Instant::now();
        for _ in 0..Throttle::FREE_ATTEMPTS {
            throttle.record_failure("peer", now);
        }
        assert_eq!(
            throttle.retry_after(&"peer", now),
            Some(Throttle::BASE_LOCKOUT)
        );
    }

    #[test]
    fn lockout_doubles_and_is_capped() {
        let mut throttle = Throttle::new();
        let now = Instant::now();
        for _ in 0..(Throttle::FREE_ATTEMPTS + 1) {
            throttle.record_failure("peer", now);
        }
        assert_eq!(
            throttle.retry_after(&"peer", now),
            Some(Throttle::BASE_LOCKOUT * 2)
        );
        for _ in 0..64 {
            throttle.record_failure("peer", now);
        }
        assert_eq!(
            throttle.retry_after(&"peer", now),
            Some(Throttle::MAX_LOCKOUT)
        );
    }

    #[test]
    fn lockout_expires() {
        let mut throttle = Throttle::new();
        let now = Instant::now();
        for _ in 0..Throttle::FREE_ATTEMPTS {
            throttle.record_failure("peer", now);
        }
        let later = now + Throttle::BASE_LOCKOUT;
        assert_eq!(throttle.retry_after(&"peer", later), None);
    }

    #[test]
    fn success_clears_failures() {
        let mut throttle = Throttle::new();
        let now = Instant::now();
        for _ in 0..10 {
            throttle.record_failure("peer", now);
        }
        throttle.record_success(&"peer");
        assert_eq!(throttle.retry_after(&"peer", now), None);
    }

    #[test]
    fn peers_are_tracked_separately() {
        let mut throttle = Throttle::new();
        let now = Instant::now();
        for _ in 0..10 {
            throttle.record_failure("bad", now);
        }
        assert_eq!(throttle.retry_after(&"good", now), None);
    }

    #[test]
    fn tracked_peers_are_bounded() {
        let mut throttle: AuthThrottle<u32> = AuthThrottle::new();
        let now = Instant::now();
        for peer in 0..2000 {
            throttle.record_failure(peer, now);
        }
        assert!(throttle.failures.len() <= 1024);
    }
}
