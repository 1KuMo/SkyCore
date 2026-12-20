fn settings_metrics(game: &Game<'_>, size: [u32;2]) {
    let gui = Game::gui_metrics(size, game.settings.gui_scale_inputs());
    skyblock_core::settings_metrics(size,[gui.width,gui.height]);
}
