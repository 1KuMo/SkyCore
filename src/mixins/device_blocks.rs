fn observe(game: &Game<'_>, pos: [i32; 3], state: i32) {
    let device = skyblock_core::device_block_position(pos);
    let terracotta = skyblock_core::observes_terracotta_timer();
    if !device && !terracotta {
        return;
    }
    let Some(level) = game.native_client_level() else {
        return;
    };
    let old = game.world.block(pos[0], pos[1], pos[2]);
    let state = horizon_world::registry::BlockStateId(state as u32);
    if !device && old == state {
        return;
    }
    let Some(new) = game.block_state_string(state) else {
        return;
    };
    if terracotta && old != state {
        skyblock_core::observe_terracotta_pot(level, pos, &new);
    }
    if device && let Some(old) = game.block_state_string(old) {
        skyblock_core::observe_device_block(level, pos, old, new);
    }
}
