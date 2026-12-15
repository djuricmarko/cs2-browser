//! Slot watcher: decides when a watched (full) server has a free slot.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::model::Addr;

pub const COOLDOWN: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watch {
    pub addr: Addr,
    pub min_free_slots: u8,
}

#[derive(Default)]
struct State {
    was_full: Option<bool>,
    last_notified: Option<Instant>,
}

#[derive(Default)]
pub struct SlotWatcher {
    states: HashMap<Addr, State>,
}

impl SlotWatcher {
    /// Forget servers that are no longer watched.
    pub fn retain(&mut self, watched: &[Watch]) {
        self.states
            .retain(|a, _| watched.iter().any(|w| w.addr == *a));
    }

    /// Feed one observation. Returns `true` when a notification should be shown:
    /// only on the transition full → free, and not more often than `COOLDOWN`.
    pub fn observe(&mut self, w: Watch, players: u32, max_players: u32, now: Instant) -> bool {
        let free = max_players.saturating_sub(players);
        let is_full = free < u32::from(w.min_free_slots.max(1));
        let st = self.states.entry(w.addr).or_default();
        let became_free = st.was_full == Some(true) && !is_full;
        st.was_full = Some(is_full);
        if !became_free {
            return false;
        }
        if st
            .last_notified
            .is_some_and(|t| now.duration_since(t) < COOLDOWN)
        {
            return false;
        }
        st.last_notified = Some(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(min: u8) -> Watch {
        Watch {
            addr: "1.1.1.1:27015".parse().unwrap(),
            min_free_slots: min,
        }
    }

    #[test]
    fn notifies_only_on_full_to_free() {
        let mut sw = SlotWatcher::default();
        let t = Instant::now();
        // First observation free: nothing (no transition).
        assert!(!sw.observe(w(1), 5, 10, t));
        assert!(!sw.observe(w(1), 10, 10, t));
        // Full → free: exactly once.
        assert!(sw.observe(w(1), 9, 10, t + Duration::from_secs(1)));
        assert!(!sw.observe(w(1), 8, 10, t + Duration::from_secs(2)));
    }

    #[test]
    fn cooldown() {
        let mut sw = SlotWatcher::default();
        let t = Instant::now();
        sw.observe(w(1), 10, 10, t);
        assert!(sw.observe(w(1), 9, 10, t));
        sw.observe(w(1), 10, 10, t + Duration::from_secs(5));
        // Within cooldown: suppressed.
        assert!(!sw.observe(w(1), 9, 10, t + Duration::from_secs(10)));
        sw.observe(w(1), 10, 10, t + Duration::from_secs(61));
        assert!(sw.observe(w(1), 9, 10, t + Duration::from_secs(62)));
    }

    #[test]
    fn min_free_slots() {
        let mut sw = SlotWatcher::default();
        let t = Instant::now();
        sw.observe(w(2), 10, 10, t);
        // One free slot is not enough when two are required.
        assert!(!sw.observe(w(2), 9, 10, t));
        assert!(sw.observe(w(2), 8, 10, t));
    }

    #[test]
    fn retain_drops_state() {
        let mut sw = SlotWatcher::default();
        let t = Instant::now();
        sw.observe(w(1), 10, 10, t);
        sw.retain(&[]);
        // State was forgotten, so this is a first observation again.
        assert!(!sw.observe(w(1), 9, 10, t));
    }
}
