use super::*;

#[test]
fn block_fragments_are_hidden_but_unrelated_gameplay_cues_remain() {
    let mut filters = Filters {
        explosion: false,
        lightning: false,
        falling_blocks: false,
        xp: false,
        fire: false,
        dead: false,
        block_break: true,
        crop_drop: true,
        block_drop: true,
    };
    for kind in [
        "minecraft:block",
        "minecraft:block_crumble",
        "minecraft:block_dust",
    ] {
        assert!(particle_matches(kind, &filters));
    }
    for kind in [
        "minecraft:block_marker",
        "minecraft:item",
        "minecraft:happy_villager",
        "minecraft:dust",
        "minecraft:crit",
        "minecraft:enchant",
    ] {
        assert!(!particle_matches(kind, &filters), "{kind}");
    }
    filters.block_break = false;
    assert!(!particle_matches("minecraft:block", &filters));
}

#[test]
fn drop_fragments_filter_crop_and_block_sprites_not_all_item_particles() {
    let mut filters = Filters::default();
    assert!(drop_particle_matches(
        "minecraft:item",
        &["minecraft:item/carrot".into()],
        &filters
    ));
    assert!(drop_particle_matches(
        "minecraft:item",
        &["minecraft:block/stone".into()],
        &filters
    ));
    assert!(!drop_particle_matches(
        "minecraft:item",
        &["minecraft:item/diamond".into()],
        &filters
    ));
    assert!(!drop_particle_matches(
        "minecraft:crit",
        &["minecraft:item/wheat".into()],
        &filters
    ));
    filters.crop_drop = false;
    filters.block_drop = false;
    assert!(!drop_particle_matches(
        "minecraft:item",
        &[
            "minecraft:item/carrot".into(),
            "minecraft:block/stone".into()
        ],
        &filters
    ));
}

#[test]
fn mage_beam_fireworks_are_not_fire_overlay_particles() {
    let filters = Filters::default();
    assert!(!particle_matches("minecraft:firework", &filters));
    assert!(!particle_matches("firework", &filters));
    assert!(particle_matches("minecraft:flame", &filters));
    assert!(particle_matches("minecraft:soul_fire_flame", &filters));
}
