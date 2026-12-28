fn draw(game: &Game<'_>, batch: &mut HudBatch, w: i32, h: i32) -> ::core::ops::ControlFlow<()> {
    for [x, y, width, height] in skyblock_core::prism_crosshair::runs() {
        batch.fill(&game.gui.atlas, w as f32 * 0.5 + x, h as f32 * 0.5 + y, width, height, u32::MAX);
    }
    ::core::ops::ControlFlow::Break(())
}
