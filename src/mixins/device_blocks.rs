fn observe(game: &Game<'_>, pos: [i32;3], state: i32) {
    if !skyblock_core::device_block_position(pos) {return;}
    if let Some(level)=game.native_client_level() {
        let old=game.world.block(pos[0],pos[1],pos[2]);
        let Some(old)=game.block_state_string(old) else {return;};
        let Some(new)=game.block_state_string(horizon_world::registry::BlockStateId(state as u32)) else {return;};
        skyblock_core::observe_device_block(level,pos,old,new);
    }
}
