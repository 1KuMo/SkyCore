fn hide(game: &mut Game<'_>, result: ()) {
    if skyblock_core::hide_lightning() {
        game.flash = 0;
    }
}
