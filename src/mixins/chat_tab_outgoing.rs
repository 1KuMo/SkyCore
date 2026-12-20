fn route_outgoing(
    game: &mut Game<'_>,
    message: &str,
    operation: impl FnOnce(&mut Game<'_>, &str) -> (),
) {
    let existing=game.ui.chat.messages.iter().map(|m|skyblock_core::ChatLineId {
        added:m.added,spans:m.content.rendered.spans.as_ptr() as usize,
        source:m.content.source.as_ref().map_or(0,|s|::std::sync::Arc::as_ptr(s) as usize),
    }).collect();
    if let Some(command)=skyblock_core::chat_tab_outgoing(message,existing) {
        // Only this manually submitted chat input changes destination; ordinary
        // commands and other mods' network calls retain their original route.
        game.send_command(&command);
    } else {
        operation(game,message);
    }
}
