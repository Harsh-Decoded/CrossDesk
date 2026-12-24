//! Which way the sound goes between this device and others.
//!
//! If two devices heard each other, each would record what it plays, which is the sound of the
//! other one, and send it back: round in circles, louder and louder. So only one of them hears
//! the other, whoever was first. If both ask at the same moment, both decide alike.

use std::collections::HashMap;
use std::sync::Arc;

use cdrp_domain::DeviceFingerprint;
use tokio::sync::watch;

/// One for the whole app, for what it hears and for what it sends.
pub struct SoundPartners {
    here: DeviceFingerprint,
    others: watch::Sender<HashMap<DeviceFingerprint, Between>>,
}

/// What is going on between this device and another one. There can be several sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Between {
    sends: usize,
    asks: usize,
    hears: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// This device sends its sound there.
    Sends,
    /// It asked for the sound of the other device.
    Asks,
    /// It gets the sound of the other device.
    Hears,
}

impl Between {
    const fn count(&mut self, way: Way) -> &mut usize {
        match way {
            Way::Sends => &mut self.sends,
            Way::Asks => &mut self.asks,
            Way::Hears => &mut self.hears,
        }
    }
}

impl std::fmt::Debug for SoundPartners {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SoundPartners").finish_non_exhaustive()
    }
}

/// One way of the sound. It ends when this is dropped.
pub(crate) struct SoundTurn {
    partners: Arc<SoundPartners>,
    other: DeviceFingerprint,
    way: Way,
}

impl Drop for SoundTurn {
    fn drop(&mut self) {
        self.partners.others.send_modify(|others| {
            if let Some(between) = others.get_mut(&self.other) {
                *between.count(self.way) -= 1;
                if *between == Between::default() {
                    others.remove(&self.other);
                }
            }
        });
    }
}

impl SoundPartners {
    /// `here` is this device.
    pub fn new(here: DeviceFingerprint) -> Arc<Self> {
        Arc::new(Self {
            here,
            others: watch::Sender::default(),
        })
    }

    /// This device may send its sound to `other`, unless it hears that device. If both asked and
    /// nobody sends yet, the device with the smaller key sends.
    pub(crate) fn try_send(self: &Arc<Self>, other: DeviceFingerprint) -> Option<SoundTurn> {
        let here_is_first = self.is_before(other);
        self.take(other, Way::Sends, |now| {
            now.hears == 0 && (now.asks == 0 || here_is_first)
        })
    }

    /// Waits until this device, which sends its sound to `other`, hears that device all the same,
    /// and has to stop. Both began at the same moment. The one with the smaller key goes on, so for
    /// that one this never ends.
    pub(crate) async fn until_it_goes_first(&self, other: DeviceFingerprint) {
        let is_heard = |others: &HashMap<_, Between>| {
            let between = others.get(&other);
            !self.is_before(other) && between.is_some_and(|now| now.hears > 0)
        };
        // Never an error: this holds the sender.
        let _ = self.others.subscribe().wait_for(is_heard).await;
    }

    fn is_before(&self, other: DeviceFingerprint) -> bool {
        self.here.as_bytes() < other.as_bytes()
    }

    /// This device may ask for the sound of `other`, unless it sends its own there.
    pub(crate) fn try_ask(self: &Arc<Self>, other: DeviceFingerprint) -> Option<SoundTurn> {
        self.take(other, Way::Asks, |now| now.sends == 0)
    }

    /// The sound of `other` comes in, so it was first.
    pub(crate) fn hears(self: &Arc<Self>, other: DeviceFingerprint) -> SoundTurn {
        self.others.send_modify(|others| {
            *others.entry(other).or_default().count(Way::Hears) += 1;
        });
        self.turn(other, Way::Hears)
    }

    /// Waits until `turn`, which is one of the functions above, gets its turn.
    pub(crate) async fn wait_for(&self, turn: impl Fn() -> Option<SoundTurn>) -> SoundTurn {
        let mut changes = self.others.subscribe();
        loop {
            if let Some(turn) = turn() {
                return turn;
            }
            // Never an error: this holds the sender.
            let _ = changes.changed().await;
        }
    }

    fn take(
        self: &Arc<Self>,
        other: DeviceFingerprint,
        way: Way,
        may: impl Fn(&Between) -> bool,
    ) -> Option<SoundTurn> {
        let taken = self.others.send_if_modified(|others| {
            let mut now = others.get(&other).copied().unwrap_or_default();
            let may = may(&now);
            if may {
                *now.count(way) += 1;
                others.insert(other, now);
            }
            may
        });
        taken.then(|| self.turn(other, way))
    }

    fn turn(self: &Arc<Self>, other: DeviceFingerprint, way: Way) -> SoundTurn {
        SoundTurn {
            partners: Arc::clone(self),
            other,
            way,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const ANA: DeviceFingerprint = DeviceFingerprint::from_bytes([1; 32]);
    const BEN: DeviceFingerprint = DeviceFingerprint::from_bytes([2; 32]);

    #[test]
    fn whoever_hears_first_keeps_it() {
        let (ana, ben) = (SoundPartners::new(ANA), SoundPartners::new(BEN));
        let _ben_asks = ben.try_ask(ANA).unwrap();
        let _ana_sends = ana.try_send(BEN).unwrap();
        let ben_hears = ben.hears(ANA);
        assert!(ana.try_ask(BEN).is_none());
        assert!(ben.try_send(ANA).is_none());
        // Others have nothing to do with it.
        let eve = DeviceFingerprint::from_bytes([3; 32]);
        assert!(ana.try_ask(eve).is_some() && ben.try_send(eve).is_some());
        drop(ben_hears);
    }

    #[test]
    fn if_both_ask_at_once_exactly_one_hears() {
        let (ana, ben) = (SoundPartners::new(ANA), SoundPartners::new(BEN));
        let _both = (ana.try_ask(BEN).unwrap(), ben.try_ask(ANA).unwrap());
        assert!(ana.try_send(BEN).is_some());
        assert!(ben.try_send(ANA).is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn if_both_send_at_once_exactly_one_goes_on() {
        let (ana, ben) = (SoundPartners::new(ANA), SoundPartners::new(BEN));
        let _both = (ana.try_send(BEN).unwrap(), ben.try_send(ANA).unwrap());
        let stops = async |here: &SoundPartners, other| {
            let stops = here.until_it_goes_first(other);
            tokio::time::timeout(Duration::from_secs(5), stops)
                .await
                .is_ok()
        };
        assert!(!stops(&ana, BEN).await && !stops(&ben, ANA).await);
        let _arrives = (ana.hears(BEN), ben.hears(ANA));
        assert!(!stops(&ana, BEN).await && stops(&ben, ANA).await);
    }

    #[test]
    fn nobody_hears_the_own_device() {
        let ana = SoundPartners::new(ANA);
        let _asks = ana.try_ask(ANA).unwrap();
        assert!(ana.try_send(ANA).is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn the_other_way_opens_when_the_first_one_ends() {
        let ana = SoundPartners::new(ANA);
        let first = (ana.try_ask(BEN).unwrap(), ana.hears(BEN));
        let partners = Arc::clone(&ana);
        let waiting = tokio::spawn(async move {
            let turn = partners.wait_for(|| partners.try_send(BEN));
            turn.await.way
        });
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert!(!waiting.is_finished());
        drop(first);
        assert_eq!(waiting.await.unwrap(), Way::Sends);
        assert!(ana.others.borrow().is_empty(), "nothing is left behind");
    }
}
