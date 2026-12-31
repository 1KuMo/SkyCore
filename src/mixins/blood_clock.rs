fn observe(game: &Game<'_>, packet: &C) {
    if let C::Ping(p) = packet {
        if let Some(level) = game.native_client_level() {
            skyblock_core::blood_server_ping(level, p.id);
            skyblock_core::mask_server_ping(level, p.id);
            skyblock_core::m7_dragon_server_ping(p.id);
            skyblock_core::terracotta_server_ping(level, p.id);
            skyblock_core::odin_timer_ping(level, p.id);
        }
    }
    let content = match packet {
        C::SystemChat(p) if !p.overlay => &p.content,
        C::DisguisedChat(p) => &p.message,
        C::PlayerPosition(p) => {
            if let Some(level) = game.native_client_level()
                && let Some(player) = &game.player
            {
                // Odin matches the teleport packet's own coordinates and look.
                let bounds = player.bounds();
                let min = bounds.min_position();
                let max = bounds.max_position();
                skyblock_core::observe_maze_teleport(
                    level,
                    [[min.x, min.y, min.z], [max.x, max.y, max.z]],
                    p.position,
                    p.yaw,
                    p.pitch,
                );
            }
            return;
        }
        C::SetTime(p) => {
            if let Some(level) = game.native_client_level() {
                skyblock_core::odin_timer_world_tick(level, p.game_time);
            }
            return;
        }
        _ => return,
    };
    if let Some(level) = game.native_client_level() {
        let component = horizon_client::scoreboard::tag_to_json(content);
        let line = horizon_client::scoreboard::comp_text(&component).plain();
        skyblock_core::odin_timer_chat(level, &line);
    }
}
