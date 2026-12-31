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
            use horizon_protocol::packets::play::relative;
            if let Some(level) = game.native_client_level()
                && let Some(player) = &game.player
                && game.riding.is_none()
            {
                let at = player.position;
                let previous = [at.x, at.y, at.z];
                let current = ::std::array::from_fn(|i| {
                    p.position[i]
                        + if p.relatives & [relative::X, relative::Y, relative::Z][i] != 0 {
                            previous[i]
                        } else {
                            0.0
                        }
                });
                let yaw = p.yaw
                    + if p.relatives & relative::Y_ROT != 0 {
                        game.yaw
                    } else {
                        0.0
                    };
                let pitch = p.pitch
                    + if p.relatives & relative::X_ROT != 0 {
                        game.pitch
                    } else {
                        0.0
                    };
                skyblock_core::observe_maze_teleport(level, previous, current, yaw, pitch);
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
