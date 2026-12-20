fn input_frame(game: &Game<'_>, batch: &HudBatch) {
    skyblock_core::chat_tab_geometry(batch.height as i32,game.ui.chat.options.width_px(),
        game.ui.chat.options.height_px(true));
    let displacement = if game.ui.in_bed_chat && game.sleeping.is_some() {
        0.0
    } else {
        game.ui.chat_opened.map_or(0.0, |at| skyblock_core::chat_input_offset(
            batch.height as i32, at.elapsed().as_nanos() as f32 / 1_000_000.0))
    };
    skyblock_core::set_chat_input_frame(displacement);
}
