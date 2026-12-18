fn dispatch(game: &Game<'_>) {
    if skyblock_core::blood_camp_active() {
        if let Some(level) = game.native_client_level() {
            skyblock_core::retain_blood_entities(level, game.armor_stands.iter()
                .filter(|a| a.health > 0.0).map(|a| a.id).collect());
        }
    }
    let playing = game.remote.is_some()
        && game.screen == super::Screen::Playing
        && !game.spectator();
    if skyblock_core::take_class_ability(game.native_client_level(), playing) {
        // Noamm Abilities(false): DROP_ALL_ITEMS, zero pos, DOWN. Deliberately
        // do not call remote_drop/take_held_drop or change the held stack.
        game.send_action(4);
    }
}
