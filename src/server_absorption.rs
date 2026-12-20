//! Display-only mirror of received absorption. Local prediction must not
//! erase server-owned shields, nor may rendering refill spent absorption.

pub struct Tracker<S> {
    scope: Option<S>,
    amount: Option<f32>,
}

impl<S: Copy + Eq> Tracker<S> {
    pub const fn new() -> Self {
        Self {
            scope: None,
            amount: None,
        }
    }

    pub fn scope(&mut self, scope: Option<S>) {
        if self.scope != scope {
            self.scope = scope;
            self.amount = None;
        }
    }

    pub fn clear(&mut self) {
        self.scope = None;
        self.amount = None;
    }

    pub fn observe(&mut self, scope: S, amount: f32) {
        self.scope(Some(scope));
        if amount.is_finite() && amount >= 0.0 {
            self.amount = Some(amount);
        }
    }

    pub fn displayed(&self, scope: S, fallback: f32) -> f32 {
        if self.scope == Some(scope) {
            self.amount.unwrap_or(fallback)
        } else {
            fallback
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shield_survives_local_ticks_until_the_server_spends_or_removes_it() {
        let mut tracker = Tracker::new();
        tracker.observe(1, 8.0);
        // Repeated local samples cannot shorten a server-owned shield.
        for _ in 0..100 {
            assert_eq!(tracker.displayed(1, 0.0), 8.0);
        }
        tracker.observe(1, 3.5);
        assert_eq!(tracker.displayed(1, 0.0), 3.5);
        tracker.observe(1, 0.0);
        assert_eq!(tracker.displayed(1, 8.0), 0.0);
        tracker.observe(1, 6.0);
        assert_eq!(tracker.displayed(1, 0.0), 6.0);
    }

    #[test]
    fn absent_metadata_uses_native_hearts_and_world_changes_drop_old_shields() {
        let mut tracker = Tracker::new();
        assert_eq!(tracker.displayed(1, 4.0), 4.0);
        tracker.observe(1, 8.0);
        assert_eq!(tracker.displayed(2, 0.0), 0.0);
        tracker.scope(Some(2));
        tracker.scope(Some(1));
        assert_eq!(tracker.displayed(1, 0.0), 0.0);
        tracker.observe(1, 8.0);
        tracker.scope(None);
        assert_eq!(tracker.displayed(1, 0.0), 0.0);
        tracker.observe(1, 8.0);
        tracker.clear();
        assert_eq!(tracker.displayed(1, 0.0), 0.0);
    }

    #[test]
    fn invalid_metadata_does_not_replace_the_last_server_amount() {
        let mut tracker = Tracker::new();
        tracker.observe(1, 3.0);
        for invalid in [f32::NAN, f32::INFINITY, -1.0] {
            tracker.observe(1, invalid);
            assert_eq!(tracker.displayed(1, 0.0), 3.0);
        }
    }
}
