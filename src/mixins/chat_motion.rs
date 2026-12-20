fn animate_chat(game: &mut Game<'_>, mut offset: [f32; 2]) -> [f32; 2] {
    if skyblock_core::chat_tabs_refresh_due() {
        game.ui.chat.reset_scroll();
        game.ui.chat.rewrap(&game.gui.atlas.font);
    }
    let Some(settings) = skyblock_core::chat_motion_settings() else { return offset; };
    // SkySoft moves the whole chat vertically; Horizon's unrelated horizontal
    // slide/fade must not be layered on top. Never write the user's options.
    if settings.messages { game.ui.chat.smooth = false; }
    if settings.hide_indicator { game.ui.chat.hide_indicator = true; }
    offset[1] += skyblock_core::chat_message_offset(
        game.ui.chat.options.line_height(), game.ui.chat.scroll != 0);
    offset
}
