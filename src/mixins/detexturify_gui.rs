fn restore(
    game: &Game<'_>,
    batch: &mut HudBatch,
    stack: &ItemStack,
    x: f32,
    y: f32,
) -> ::core::ops::ControlFlow<()> {
    thread_local! {
        static REDRAWING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if REDRAWING.get() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let scale = if stack.item.as_ref() == "minecraft:player_head" {
        skyblock_core::gui_head_scale()
    } else {
        1.0
    };
    let visual = skycore_detexturify::visual_stack(game, stack);
    if visual.is_none() && scale == 1.0 {
        return ::core::ops::ControlFlow::Continue(());
    }

    let start = batch.vertices.len();
    REDRAWING.set(true);
    game.draw_item_model(batch, visual.as_ref().unwrap_or(stack), x, y);
    REDRAWING.set(false);
    if scale != 1.0 {
        batch.scale_since(start, x + 8.0, y + 8.0, scale, scale);
    }
    ::core::ops::ControlFlow::Break(())
}
