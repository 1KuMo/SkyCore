fn click_tab(game: &mut Game<'_>) -> ::core::ops::ControlFlow<()> {
    if skyblock_core::click_chat_tab([game.cursor.0,game.cursor.1],0) {
        if let Some(screen)=game.ui.chat_screen.as_mut() { screen.input.focused=true; }
        game.pad.menu.clear_focus();
        ::core::ops::ControlFlow::Break(())
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
