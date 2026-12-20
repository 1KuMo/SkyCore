fn animate_input(
    batch: &mut HudBatch,
    atlas: &::horizon_client_render::hud::HudAtlas,
    draws: &[::horizon_client_render::screen_draw::Draw],
    operation: impl FnOnce(&mut HudBatch, &::horizon_client_render::hud::HudAtlas,
        &[::horizon_client_render::screen_draw::Draw]) -> Option<usize>,
) -> Option<usize> {
    let start = batch.vertices.len();
    let displacement = skyblock_core::chat_input_frame();
    let result = operation(batch, atlas, draws);
    for (label,rect) in skyblock_core::chat_tab_widgets() {
        ::horizon_client_render::widgets::record(label,rect,true);
    }
    for vertex in &mut batch.vertices[start..] { vertex.pos[1] += displacement; }
    result
}
