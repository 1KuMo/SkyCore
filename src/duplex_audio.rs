//! Filter only the closely spaced follow-up launch sound of a local Duplex Terminator.
use mod_api::{EntityRef, Flow, Hand, HostSide, Identifier, LevelRef, Tag};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const FOLLOW_UP: Duration = Duration::from_millis(150);

#[derive(Default)]
pub(super) struct DuplexAudio {
    previous: Option<(LevelRef, Instant, [f64; 3])>,
}

impl super::State {
    pub(super) fn duplex_sound(
        &self,
        host: HostSide<'_>,
        sound: &Identifier,
        position: Option<(LevelRef, [f64; 3])>,
        emitter: Option<EntityRef>,
    ) -> Flow {
        let HostSide::Client(host) = host else {
            return Flow::Continue;
        };
        if sound.path() != "entity.arrow.shoot"
            || sound.namespace() != "minecraft"
            || !self.in_skyblock.load(Ordering::Relaxed)
            || !self.config.get().is_some_and(|config| config.mute_duplex)
        {
            return Flow::Continue;
        }
        let Some(player) = host.local_player() else {
            return Flow::Continue;
        };
        let local = player.entity();
        if emitter.is_some_and(|entity| entity != local) {
            return Flow::Continue;
        }
        let (Some(level), Some(at)) = (player.level(host), local.position(host)) else {
            return Flow::Continue;
        };
        let (sound_level, sound_at) = position.unwrap_or((level, at));
        if sound_level != level || !near_shooter(sound_at, at) {
            return Flow::Continue;
        }
        let held = host.local_held_stack(Hand::Main);
        let mut state = self.duplex_audio.lock().unwrap();
        if !held
            .as_ref()
            .and_then(crate::economy::custom_tag)
            .is_some_and(has_duplex)
        {
            state.previous = None;
            return Flow::Continue;
        }
        if state.follow_up(level, Instant::now(), sound_at) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

impl DuplexAudio {
    fn follow_up(&mut self, level: LevelRef, now: Instant, at: [f64; 3]) -> bool {
        if let Some((last_level, last, origin)) = self.previous
            && last_level == level
            && now.duration_since(last) <= FOLLOW_UP
            && near_shooter(at, origin)
        {
            self.previous = None;
            return true;
        }
        self.previous = Some((level, now, at));
        false
    }
}

fn near_shooter(sound: [f64; 3], shooter: [f64; 3]) -> bool {
    let [x, y, z] = std::array::from_fn(|i| sound[i] - shooter[i]);
    x * x + z * z <= 1.25_f64.powi(2) && y.abs() <= 2.0
}

fn has_duplex(data: &Tag) -> bool {
    if !matches!(data.get("id"), Some(Tag::String(id)) if id.to_string_lossy() == "TERMINATOR") {
        return false;
    }
    // Hypixel still stores Duplex under its original Reiterate identifier.
    match data
        .get("enchantments")
        .and_then(|enchants| enchants.get("ultimate_reiterate"))
    {
        Some(Tag::Byte(level)) => *level > 0,
        Some(Tag::Short(level)) => *level > 0,
        Some(Tag::Int(level)) => *level > 0,
        Some(Tag::Long(level)) => *level > 0,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancels_only_one_nearby_follow_up_before_the_next_shot() {
        let level = LevelRef::new(
            mod_api::WorldEpoch::new(1),
            mod_api::DimensionKey::OVERWORLD,
        );
        let mut audio = DuplexAudio::default();
        let start = Instant::now();
        let at = [0.0, 100.0, 0.0];
        assert!(!audio.follow_up(level, start, at));
        assert!(audio.follow_up(level, start + Duration::from_millis(50), at));
        assert!(!audio.follow_up(level, start + Duration::from_millis(210), at));
        assert!(audio.follow_up(level, start + Duration::from_millis(260), at));
        assert!(!audio.follow_up(level, start + Duration::from_millis(400), at));
        assert!(!audio.follow_up(level, start + Duration::from_millis(600), at));
        assert!(!audio.follow_up(level, start + Duration::from_millis(640), [2.0, 100.0, 0.0]));
    }
}
