fn observe(game: &Game<'_>, pos: [i32; 3], state: i32) {
    let device = skyblock_core::device_block_position(pos);
    let terracotta = skyblock_core::observes_terracotta_timer();
    let statue = skyblock_core::m7_dragon_statue_at(pos);
    let livid = pos == skyblock_core::LIVID_WOOL;
    if !device && !terracotta && !statue && !livid {
        return;
    }
    let Some(level) = game.native_client_level() else {
        return;
    };
    let old = game.world.block(pos[0], pos[1], pos[2]);
    let state = horizon_world::registry::BlockStateId(state as u32);
    if !device && !livid && old == state {
        return;
    }
    let Some(new) = game.block_state_string(state) else {
        return;
    };
    if livid {
        skyblock_core::observe_livid_wool(level, &new);
    }
    if terracotta && old != state {
        skyblock_core::observe_terracotta_pot(level, pos, &new);
    }
    if statue
        && matches!(
            new.as_str(),
            "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
        )
    {
        skyblock_core::observe_m7_dragon_statue_gone(level, pos);
    }
    if device && let Some(old) = game.block_state_string(old) {
        skyblock_core::observe_device_block(level, pos, old, new);
    }
}
