fn hide() -> ::core::ops::ControlFlow<()> {
    if skyblock_core::hide_block_particles() {
        ::core::ops::ControlFlow::Break(())
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
