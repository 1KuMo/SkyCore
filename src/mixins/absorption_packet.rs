fn observe(game: &Game<'_>, packet: &C) {
    use horizon_protocol::entity_data::Value;
    // Login/respawn can reuse an entity ID and a world handle.
    if ::std::matches!(packet, C::Login(_) | C::Respawn(_)) {
        skyblock_core::clear_server_absorption();
        skyblock_core::reset_m7_dragon_packets();
        skyblock_core::clear_terracotta_timer();
        return;
    }
    let Some(remote) = game.remote.as_ref() else {
        return;
    };
    let Some(level) = game.native_client_level() else {
        return;
    };
    match packet {
        C::LevelParticles(p)
            if p.count == 20
                && p.dist == [2.0, 3.0, 2.0]
                && p.max_speed == [0.0; 3]
                && remote
                    .builtin
                    .get("minecraft:particle_type")
                    .and_then(|registry| registry.name(p.particle.id))
                    == Some("minecraft:flame") =>
        {
            skyblock_core::observe_m7_dragon_particles(level, p.pos);
        }
        C::SetEquipment(p)
            if p.slots.iter().any(|(_, stack)| {
                stack.as_ref().is_some_and(|stack| {
                    stack.count > 0
                        && remote
                            .builtin
                            .get("minecraft:item")
                            .and_then(|registry| registry.name(stack.item))
                            == Some("minecraft:packed_ice")
                })
            }) =>
        {
            skyblock_core::observe_m7_dragon_spray(level, p.id as u32);
        }
        C::SetEntityData(data) if data.id == remote.entity_id => {
            for (index, _, value) in &data.values {
                // Pinned protocol: Player.DATA_PLAYER_ABSORPTION_ID.
                if let (17, Value::Float(amount)) = (index, value) {
                    skyblock_core::observe_server_absorption(level, remote.entity_id, *amount);
                }
            }
        }
        C::SetHealth(health) if health.health <= 0.0 => {
            skyblock_core::clear_server_absorption();
        }
        _ => {}
    }
}
