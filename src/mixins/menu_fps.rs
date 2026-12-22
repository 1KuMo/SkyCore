fn intercept(game: &Game<'_>) -> ::core::ops::ControlFlow<i32> {
    let menu = game.title.is_some() || game.screen != Screen::Playing;
    let Some(option) = skyblock_core::menu_fps_override(game.focused, menu, || {
        // Keep the calibration benchmark's deliberate frame limit intact.
        super::graphics_tuning::running()
            || game
                .window
                .as_ref()
                .is_some_and(|w| w.is_minimized().unwrap_or(false))
    }) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    // Explicitly uncapped means no battery or native-mod cap either.
    // Background/minimized windows and gameplay keep Horizon's normal path.
    ::core::ops::ControlFlow::Break(option)
}
