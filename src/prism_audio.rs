//! Active Enhanced Sound Control profile from Prism.
use mod_api::PlaySoundEvent;

pub(super) fn tune(event: &mut PlaySoundEvent<'_>, in_dungeon: impl FnOnce() -> bool) {
    let Some(sound) = event.sound.as_mut() else {
        return;
    };
    let id = sound.identifier.as_str();
    // Hypixel can send the same mob effect on different mixer groups.
    let mob_death = id.starts_with("minecraft:entity.")
        && id.ends_with(".death")
        && id != "minecraft:entity.player.death"
        && in_dungeon();
    let gain = match id {
        _ if mob_death => 0.0,
        "minecraft:entity.enderman.stare" => 0.0,
        "minecraft:block.end_portal.spawn" => 0.7,
        "minecraft:block.end_portal_frame.fill"
        | "minecraft:block.portal.travel"
        | "minecraft:block.portal.trigger" => 0.8,
        "minecraft:block.portal.ambient" | "minecraft:entity.phantom.hurt" => 0.3,
        "minecraft:entity.enderman.ambient" => 0.6,
        "minecraft:entity.enderman.death"
        | "minecraft:entity.enderman.hurt"
        | "minecraft:entity.enderman.scream" => 0.35,
        "minecraft:entity.lightning_bolt.impact" | "minecraft:entity.lightning_bolt.thunder" => 0.5,
        "minecraft:entity.phantom.ambient" | "minecraft:entity.phantom.swoop" => 0.1,
        "minecraft:entity.phantom.bite" | "minecraft:entity.phantom.flap" => 0.2,
        "minecraft:entity.phantom.death" => 0.25,
        _ => return,
    };
    if gain == 0.0 && event.starting {
        *event.sound = None;
    } else {
        sound.volume *= gain;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::SoundPlay;

    fn volume(id: &str, dungeon: bool) -> Option<f32> {
        let original = SoundPlay::ui(id).with_volume(0.8);
        let mut sound = Some(original.clone());
        tune(
            &mut PlaySoundEvent {
                instance: 1,
                starting: true,
                original: &original,
                sound: &mut sound,
            },
            || dungeon,
        );
        sound.map(|sound| sound.volume)
    }

    #[test]
    fn dungeon_mob_deaths_are_muted_separately_from_alerts_and_profile_gains() {
        assert_eq!(volume("minecraft:entity.zombie.death", true), None);
        assert_eq!(volume("minecraft:entity.zombie.death", false), Some(0.8));
        assert_eq!(volume("minecraft:entity.player.death", true), Some(0.8));
        assert_eq!(volume("minecraft:block.note_block.pling", true), Some(0.8));
        assert_eq!(volume("minecraft:entity.enderman.stare", false), None);
        assert_eq!(
            volume("minecraft:entity.enderman.death", false),
            Some(0.8 * 0.35)
        );
    }
}
