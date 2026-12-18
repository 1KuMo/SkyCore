//! Noamm's non-ultimate binding: one manually requested DROP_ALL_ITEMS intent.
//! Never invokes the client's drop/prediction path.
use mod_api::LevelRef;
use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Default)]
struct Pending(VecDeque<(LevelRef, Instant)>);
impl Pending {
    fn press(&mut self, level: LevelRef, now: Instant) {
        if self.0.len() < 4 {
            self.0.push_back((level, now));
        }
    }
    fn take(&mut self, level: Option<LevelRef>, playing: bool, now: Instant) -> bool {
        if !playing {
            self.0.clear();
            return false;
        }
        while let Some((sent_level, at)) = self.0.pop_front() {
            if level == Some(sent_level)
                && now.saturating_duration_since(at) <= Duration::from_millis(250)
            {
                return true;
            }
        }
        false
    }
}
static PENDING: Mutex<Pending> = Mutex::new(Pending(VecDeque::new()));
pub(super) fn request(level: LevelRef) {
    PENDING.lock().unwrap().press(level, Instant::now());
}
pub fn take(level: Option<LevelRef>, playing: bool) -> bool {
    PENDING.lock().unwrap().take(level, playing, Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manual_requests_are_one_shot_short_lived_and_never_cross_screens_or_worlds() {
        let level = LevelRef::new(
            mod_api::WorldEpoch::new(1),
            mod_api::DimensionKey::OVERWORLD,
        );
        let other = LevelRef::new(
            mod_api::WorldEpoch::new(2),
            mod_api::DimensionKey::OVERWORLD,
        );
        let now = Instant::now();
        let mut pending = Pending::default();
        pending.press(level, now);
        assert!(pending.take(Some(level), true, now));
        assert!(!pending.take(Some(level), true, now));
        pending.press(level, now);
        assert!(!pending.take(Some(other), true, now));
        pending.press(level, now);
        assert!(!pending.take(Some(level), false, now));
        assert!(!pending.take(Some(level), true, now));
        pending.press(level, now);
        assert!(!pending.take(Some(level), true, now + Duration::from_millis(251)));
    }
}
