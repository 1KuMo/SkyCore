fn observe(game: &Game<'_>, packet: &C) {
    if let C::Ping(p) = packet {
        if let Some(level) = game.native_client_level() {
            skyblock_core::blood_server_ping(level, p.id);
        }
    }
}
