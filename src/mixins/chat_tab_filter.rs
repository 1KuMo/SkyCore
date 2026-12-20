fn filter_tab(message: &Message) -> ::core::ops::ControlFlow<usize> {
    let content=&message.content;
    let id=skyblock_core::ChatLineId {
        added:message.added,spans:content.rendered.spans.as_ptr() as usize,
        source:content.source.as_ref().map_or(0,|s|::std::sync::Arc::as_ptr(s) as usize),
    };
    let plain=content.strip_legacy().plain();
    let prefix=content.rendered.spans.first().filter(|first|
        content.rendered.spans.len()>=2
        && first.style.color==Some(::horizon_client_core::text::DARK_GRAY)
        && skyblock_core::is_chat_timestamp_node(&first.text));
    let original=prefix.and_then(|p|plain.strip_prefix(p.text.as_str())).unwrap_or(&plain);
    if skyblock_core::chat_tab_visible(id,original,message.source==ChatSource::Client) {
        ::core::ops::ControlFlow::Continue(())
    } else {
        // Keep the Message (including its signature), suppress only its wrapped
        // display lines. Native rewrap reveals it again when the tab changes.
        ::core::ops::ControlFlow::Break(0)
    }
}
