//! Filter the lower-pitched follow-up sound measured on a Duplex Terminator.
use mod_api::{SoundPlay, SoundSource};

pub(super) fn is_follow_up(sound: &SoundPlay) -> bool {
    sound.identifier == "minecraft:entity.arrow.shoot"
        && sound.source == SoundSource::Master
        && (sound.pitch - 0.698_412_7).abs() < 0.0001
        && sound.volume == 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_the_duplex_signature_without_matching_the_primary_shot() {
        let shoot = "minecraft:entity.arrow.shoot";
        let primary = SoundPlay::at(shoot, SoundSource::Neutral, [0.0; 3]).with_pitch(1.158_730_1);
        let above = SoundPlay::at(shoot, SoundSource::Master, [0.0, 12.0, 0.0])
            .with_pitch(0.698_412_7)
            .with_volume(0.5);
        assert!(is_follow_up(&above));
        assert!(!is_follow_up(&primary));
        assert!(!is_follow_up(&above.clone().with_pitch(1.0)));
        let mut hit = above;
        hit.identifier = "minecraft:entity.arrow.hit".into();
        assert!(!is_follow_up(&hit));
    }
}
