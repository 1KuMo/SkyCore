fn hide() -> ::core::ops::ControlFlow<()> {
    if skyblock_core::hide_falling_block_models() {
        ::core::ops::ControlFlow::Break(())
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
