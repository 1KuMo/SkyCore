fn hide() -> ::core::ops::ControlFlow<Vec<horizon_client::gfx::lightning::Bolt>> {
    if skyblock_core::hide_lightning() {
        ::core::ops::ControlFlow::Break(Vec::new())
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
