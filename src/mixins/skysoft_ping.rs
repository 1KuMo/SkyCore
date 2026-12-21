fn ping(game: &Game<'_>) {
    if game.remote.is_none() || game.replay.playing() {
        return;
    }
    let Some(level) = game.native_client_level() else {
        return;
    };
    let time = game.debug_millis();
    if skyblock_core::should_send_server_ping(level, time) {
        use horizon_protocol::packets::{play::Serverbound, status::Ping};
        game.send_play(Serverbound::PingRequest(Ping { time }));
    }
}
