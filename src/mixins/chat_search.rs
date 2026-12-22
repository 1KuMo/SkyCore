fn chat_search(game: &Game<'_>) -> ::core::ops::ControlFlow<ChatOptions> {
    let mut options = game.settings.extras.pvp.chat;
    options.search = skyblock_core::chat_search_enabled();
    ::core::ops::ControlFlow::Break(options)
}
