fn observe(game: &Game<'_>, packet: &C) {
    use horizon_protocol::entity_data::Value;
    // Login/respawn can reuse an entity ID and a world handle.
    if ::std::matches!(packet, C::Login(_) | C::Respawn(_)) {
        skyblock_core::clear_server_absorption();
        return;
    }
    let Some(remote) = game.remote.as_ref() else {
        return;
    };
    let Some(level) = game.native_client_level() else {
        return;
    };
    match packet {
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
