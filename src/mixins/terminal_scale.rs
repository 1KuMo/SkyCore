fn terminal_scale(size: [u32; 2], inputs: horizon_client_render::hud::GuiScale) -> ::core::ops::ControlFlow<GuiMetrics> {
    match skyblock_core::terminal_gui_scale_override() {
        Some(requested) => {
            let gui = horizon_client_input::window::GuiSize::new(size, requested, inputs.unicode);
            ::core::ops::ControlFlow::Break(GuiMetrics {
                screen: size,
                gui,
                scale: gui.scale as f32,
                width: gui.size[0] as f32,
                height: gui.size[1] as f32,
            })
        }
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
