fn observe(game: &Game<'_>, packet: &C) {
    use horizon_protocol::entity_data::Value;
    // Login/respawn can reuse an entity ID and a world handle.
    if ::std::matches!(packet, C::Login(_) | C::Respawn(_)) {
        skyblock_core::clear_server_absorption();
        skyblock_core::reset_m7_dragon_packets();
        skyblock_core::clear_terracotta_timer();
        skyblock_core::reset_server_time();
        return;
    }
    let Some(remote) = game.remote.as_ref() else {
        return;
    };
    let Some(level) = game.native_client_level() else {
        return;
    };
    match packet {
        C::SetTime(p) => skyblock_core::observe_server_time(level, p.game_time, game.clock.rate()),
        C::PongResponse(p) => skyblock_core::observe_server_pong(level, p.time),
        C::AddEntity(p)
            if remote
                .builtin
                .get("minecraft:entity_type")
                .and_then(|registry| registry.name(p.kind))
                == Some("minecraft:ender_dragon") =>
        {
            skyblock_core::observe_m7_dragon_spawn(level, p.id as u32, p.position);
        }
        C::AddEntity(p) => skyblock_core::remove_m7_dragon_entity(level, p.id as u32),
        C::RemoveEntities(p) => {
            for &id in &p.ids {
                skyblock_core::remove_m7_dragon_entity(level, id as u32);
            }
        }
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
        C::SetEntityData(data)
            if remote
                .entities
                .get(&data.id)
                .is_some_and(|entity| entity.kind == "minecraft:ender_dragon") =>
        {
            for (index, _, value) in &data.values {
                if let (9, Value::Float(hp)) = (index, value) {
                    skyblock_core::observe_m7_dragon_health(level, data.id as u32, *hp);
                }
            }
        }
        C::SetHealth(health) if health.health <= 0.0 => {
            skyblock_core::clear_server_absorption();
        }
        _ => {}
    }
}
