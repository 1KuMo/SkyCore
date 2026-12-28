//! Filter the lower-pitched follow-up sound measured on a Duplex Terminator.
use mod_api::{EntityRef, Flow, HostSide, Identifier, LevelRef, SoundSource};
use std::sync::atomic::Ordering;

impl super::State {
    pub(super) fn duplex_sound(
        &self,
        host: HostSide<'_>,
        position: Option<(LevelRef, [f64; 3])>,
        emitter: Option<EntityRef>,
    ) -> Flow {
        let HostSide::Client(host) = host else {
            return Flow::Continue;
        };
        if !self.in_skyblock.load(Ordering::Relaxed)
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
        if let Some((level, sound_at)) = position {
            let near = local
                .position(host)
                .is_some_and(|at| near_shooter(sound_at, at));
            if player.level(host) != Some(level) || !near {
                return Flow::Continue;
            }
        }
        Flow::Cancel
    }
}

pub(super) fn is_follow_up(
    sound: &Identifier,
    source: SoundSource,
    pitch: f32,
    volume: f32,
) -> bool {
    sound.path() == "entity.arrow.shoot"
        && sound.namespace() == "minecraft"
        && source == SoundSource::Master
        && (pitch - 0.698_412_7).abs() < 0.0001
        && volume == 0.5
}

fn near_shooter(sound: [f64; 3], shooter: [f64; 3]) -> bool {
    // The effect is placed ahead of the bow, rather than at the player's feet.
    sound
        .into_iter()
        .zip(shooter)
        .map(|(sound, player)| (sound - player).powi(2))
        .sum::<f64>()
        <= 4.5_f64.powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_the_duplex_signature_without_matching_the_primary_shot() {
        let shoot = Identifier::parse_namespaced("minecraft:entity.arrow.shoot").unwrap();
        let hit = Identifier::parse_namespaced("minecraft:entity.arrow.hit").unwrap();
        assert!(is_follow_up(&shoot, SoundSource::Master, 0.698_412_7, 0.5));
        assert!(near_shooter([-2.20, 1.50, 1.63], [0.0; 3]));
        assert!(!near_shooter([5.0, 0.0, 0.0], [0.0; 3]));
        assert!(!is_follow_up(
            &shoot,
            SoundSource::Neutral,
            1.158_730_1,
            1.0
        ));
        assert!(!is_follow_up(&shoot, SoundSource::Master, 1.0, 0.5));
        assert!(!is_follow_up(&hit, SoundSource::Master, 0.698_412_7, 0.5));
    }
}
