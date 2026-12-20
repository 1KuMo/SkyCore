fn intercept(game: &Game<'_>) -> ::core::ops::ControlFlow<i32> {
    // Keep the calibration benchmark's deliberate frame limit intact.
    if super::graphics_tuning::running() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let minimized = game
        .window
        .as_ref()
        .is_some_and(|w| w.is_minimized().unwrap_or(false));
    let menu = game.title.is_some() || game.screen != Screen::Playing;
    let Some(option) = skyblock_core::menu_fps_override(game.focused, minimized, menu) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    // Battery mode still has its explicit cap; otherwise 260 means no limiter
    // in menus, inventory, chat, pause and other focused screens.
    let limit = game
        .settings
        .horizon
        .battery_limit(option, game.title.is_none(), game.focused);
    let mut hooked = limit;
    game.native_framerate_limit(game.focused, minimized, game.title.is_none(), &mut hooked);
    ::core::ops::ControlFlow::Break(if hooked >= 1 {
        hooked.min(limit)
    } else {
        limit
    })
}
