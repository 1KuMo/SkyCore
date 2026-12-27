fn snapshot_chat_copy(game: &Game<'_>) {
    skyblock_core::observe_chat_copy(None);
    if game.screen != Screen::Chat || game.dialog_open() || game.active_editor_overlay().is_some() {
        skyblock_core::chat_tab_keyboard_ready(false);
        return;
    }
    let Some(screen) = game.ui.chat_screen.as_ref() else { return; };
    skyblock_core::chat_tab_keyboard_ready(screen.value().is_empty() && !screen.suggestions_visible());
    let chat = &game.ui.chat;
    skyblock_core::chat_tab_geometry(screen.height,chat.options.width_px(),chat.options.height_px(true));
    let (x, y) = game.cursor.input();
    let Some(row) = skyblock_core::chat_copy_hovered_row(
        [x, y], screen.height as f32, chat.options.scale,
        chat.options.width_px(), chat.options.line_height(), chat.lines_per_page(true), chat.scroll,
    ) else { return; };
    let Some(line) = chat.lines.get(row) else { return; };
    // Locate the actual parent, including wrapped/filtered messages. Do not
    // remove a clock-shaped substring from ordinary user text.
    let mut end = 0usize;
    let parent = chat.messages.iter().find(|message| {
        end = end.saturating_add(message.wrapped);
        row < end
    });
    let prefix = parent.and_then(|m| {
        let spans = &m.content.rendered.spans;
        let first = spans.first()?;
        (spans.len() >= 2 && first.style.color == Some(::horizon_client_core::text::DARK_GRAY)
            && skyblock_core::is_chat_timestamp_node(&first.text)).then_some(first.text.as_str())
    });
    let text = prefix.and_then(|p| line.message.strip_prefix(p)).unwrap_or(&line.message);
    skyblock_core::observe_chat_copy(Some(text.to_owned()));
}
