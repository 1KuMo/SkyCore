fn show() -> ::core::ops::ControlFlow<bool> {
    if skyblock_core::prism_crosshair::enabled() {
        return ::core::ops::ControlFlow::Break(true);
    }
    ::core::ops::ControlFlow::Continue(())
}
