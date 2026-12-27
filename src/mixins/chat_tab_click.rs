fn click_tab(game: &mut Game<'_>) -> ::core::ops::ControlFlow<()> {
    let (x, y) = game.cursor.input();
    if skyblock_core::click_chat_tab([x, y], 0) {
        if let Some(screen)=game.ui.chat_screen.as_mut() { screen.input.focused=true; }
        game.pad.menu.clear_focus();
        ::core::ops::ControlFlow::Break(())
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
