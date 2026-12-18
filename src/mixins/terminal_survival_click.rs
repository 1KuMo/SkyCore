fn terminal_survival_click(
    menu: &str,
    clicks: &[MenuClick],
    creative: bool,
) -> ::core::ops::ControlFlow<Option<Vec<(Option<usize>, i32, Input)>>> {
    if !creative {
        if let [MenuClick::Clone { slot }] = clicks {
            if skyblock_core::claim_manual_terminal_clone(*slot) {
                // Only bypass the wrapper's creative-only classification.
                // Keep menu/slot validation, real survival prediction and
                // normal ContainerClick dispatch unchanged.
                return ::core::ops::ControlFlow::Break(client_click_ops(menu, clicks, true));
            }
        }
    }
    ::core::ops::ControlFlow::Continue(())
}
