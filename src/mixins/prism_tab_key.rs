fn observe(game: &Game<'_>) {
    skyblock_core::observe_prism_tab_key(
        game.keys.held(horizon_client::actions::Action::Playerlist),
    );
}
