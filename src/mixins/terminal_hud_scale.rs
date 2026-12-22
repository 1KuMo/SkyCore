fn terminal_hud_scale(
    batch: &mut HudBatch,
    size: [u32; 2],
    mut inputs: horizon_client_render::hud::GuiScale,
    operation: impl FnOnce(&mut HudBatch, [u32; 2], horizon_client_render::hud::GuiScale) -> (),
) {
    if let Some(requested) = skyblock_core::terminal_gui_scale_override() {
        inputs.requested = requested;
    }
    operation(batch, size, inputs);
}
