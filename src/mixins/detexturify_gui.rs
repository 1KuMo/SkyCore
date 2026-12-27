fn restore(
    game: &Game<'_>,
    batch: &mut HudBatch,
    stack: &ItemStack,
    x: f32,
    y: f32,
) -> ::core::ops::ControlFlow<()> {
    let Some(visual) = skycore_detexturify::visual_stack(game, stack) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    game.draw_item_model(batch, &visual, x, y);
    ::core::ops::ControlFlow::Break(())
}
