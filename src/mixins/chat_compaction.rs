fn compact_chat(chat: &mut Chat, message: &mut Message) {
    // The pinned native prebuild does not apply the startup capacity query
    // reliably. Extend before insertion too; never shrink another mod's limit.
    let requested = skyblock_core::current_chat_history_limit();
    if (requested as usize) > chat.history_capacity() {
        chat.configure_history_capacity(requested);
    }
    use ::serde_json::Value;
    use ::horizon_client_core::text::{ClickEvent, InlineObject, Style, Text as CoreText};
    use ::horizon_core::nbt::Tag;

    fn opt(value: Option<Value>) -> Value {
        match value {
            Some(value) => Value::Array(vec![value]),
            None => Value::Null,
        }
    }

    fn units(values: &[u16]) -> Value {
        Value::Array(values.iter().map(|unit| Value::from(*unit as u64)).collect())
    }

    fn tag(value: &Tag) -> Value {
        match value {
            Tag::End => Value::Array(vec![Value::from(0u64)]),
            Tag::Byte(v) => Value::Array(vec![Value::from(1u64), Value::from(*v as i64)]),
            Tag::Short(v) => Value::Array(vec![Value::from(2u64), Value::from(*v as i64)]),
            Tag::Int(v) => Value::Array(vec![Value::from(3u64), Value::from(*v as i64)]),
            Tag::Long(v) => Value::Array(vec![Value::from(4u64), Value::from(*v)]),
            Tag::Float(v) => Value::Array(vec![Value::from(5u64), Value::from(*v as u64)]),
            Tag::Double(v) => Value::Array(vec![Value::from(6u64), Value::from(*v)]),
            Tag::ByteArray(v) => Value::Array(vec![
                Value::from(7u64),
                Value::Array(v.iter().map(|b| Value::from(*b as u64)).collect()),
            ]),
            Tag::String(v) => Value::Array(vec![Value::from(8u64), units(&v.0)]),
            Tag::List(v) => Value::Array(vec![
                Value::from(9u64),
                Value::Array(v.iter().map(tag).collect()),
            ]),
            Tag::Compound(v) => Value::Array(vec![
                Value::from(10u64),
                Value::Array(
                    v.iter()
                        .map(|(key, value)| {
                            Value::Array(vec![units(&key.0), tag(value)])
                        })
                        .collect(),
                ),
            ]),
            Tag::IntArray(v) => Value::Array(vec![
                Value::from(11u64),
                Value::Array(v.iter().map(|n| Value::from(*n as i64)).collect()),
            ]),
            Tag::LongArray(v) => Value::Array(vec![
                Value::from(12u64),
                Value::Array(v.iter().map(|n| Value::from(*n)).collect()),
            ]),
        }
    }

    fn click(value: &ClickEvent) -> Value {
        match value {
            ClickEvent::OpenUrl(text) => {
                Value::Array(vec![Value::from(0u64), Value::String(text.clone())])
            }
            ClickEvent::ChangePage(page) => {
                Value::Array(vec![Value::from(1u64), Value::from(*page as i64)])
            }
            ClickEvent::SuggestCommand(text) => {
                Value::Array(vec![Value::from(2u64), Value::String(text.clone())])
            }
            ClickEvent::RunCommand(text) => {
                Value::Array(vec![Value::from(3u64), Value::String(text.clone())])
            }
            ClickEvent::CopyToClipboard(text) => {
                Value::Array(vec![Value::from(4u64), Value::String(text.clone())])
            }
            ClickEvent::ShowDialog(dialog) => {
                Value::Array(vec![Value::from(5u64), tag(dialog)])
            }
            ClickEvent::Custom { id, payload } => Value::Array(vec![
                Value::from(6u64),
                Value::String(id.clone()),
                opt(payload.as_deref().map(tag)),
            ]),
            ClickEvent::OpenFile(path) => {
                Value::Array(vec![Value::from(7u64), Value::String(path.clone())])
            }
            ClickEvent::Profiler(path) => {
                Value::Array(vec![Value::from(8u64), Value::String(path.clone())])
            }
        }
    }

    fn inline_object(value: &InlineObject) -> Value {
        match value {
            InlineObject::Player {
                profile,
                hat,
                fallback,
            } => Value::Array(vec![
                Value::from(0u64),
                profile.as_ref().clone(),
                Value::Bool(*hat),
                Value::String(fallback.clone()),
            ]),
            InlineObject::Atlas {
                atlas,
                sprite,
                fallback,
            } => Value::Array(vec![
                Value::from(1u64),
                Value::String(atlas.clone()),
                Value::String(sprite.clone()),
                Value::String(fallback.clone()),
            ]),
        }
    }

    fn text(value: &CoreText) -> Value {
        Value::Array(
            value
                .rendered
                .spans
                .iter()
                .map(|span| {
                    Value::Array(vec![
                        Value::String(span.text.clone()),
                        style(&span.style),
                    ])
                })
                .collect(),
        )
    }

    fn style(value: &Style) -> Value {
        Value::Array(vec![
            opt(value.color.map(|color| Value::from(color as u64))),
            opt(value.shadow_color.map(|color| Value::from(color as u64))),
            opt(value.bold.map(Value::Bool)),
            opt(value.italic.map(Value::Bool)),
            opt(value.underlined.map(Value::Bool)),
            opt(value.strikethrough.map(Value::Bool)),
            opt(value.obfuscated.map(Value::Bool)),
            opt(value.click.as_ref().map(click)),
            opt(value.hover.as_deref().map(text)),
            opt(value.hover_item.as_deref().map(|item| item.clone())),
            opt(value.hover_entity.as_deref().map(|entity| entity.clone())),
            opt(value.insertion.clone().map(Value::String)),
            opt(value.font.clone().map(Value::String)),
            opt(value.inline_object.as_ref().map(inline_object)),
        ])
    }

    fn is_divider(value: &CoreText) -> bool {
        let stripped = value.strip_legacy().plain();
        let mut length = 0usize;
        for character in stripped.chars() {
            if character != '-' && character != '=' && character != '\u{25ac}' {
                return false;
            }
            length += character.len_utf16();
        }
        length > 5
    }

    fn line_id(value: &CoreText, added: u64) -> skyblock_core::ChatLineId {
        skyblock_core::ChatLineId {
            added,
            spans: value.rendered.spans.as_ptr() as usize,
            source: value
                .source
                .as_ref()
                .map_or(0, |source| ::std::sync::Arc::as_ptr(source) as usize),
        }
    }

    if !chat.shows(message.source) {
        return;
    }
    if skyblock_core::chat_tabs_prune_due() {
        skyblock_core::retain_chat_tab_ids(chat.messages.iter()
            .map(|m|line_id(&m.content,m.added)).collect());
    }
    let mut tab_text=message.content.strip_legacy().plain();
    let divider = is_divider(&message.content);
    let compact = skyblock_core::chat_compaction_enabled();
    let key = if divider || !compact {
        String::new()
    } else {
        let json = ::serde_json::to_string(&text(&message.content))
            .unwrap_or_else(|_| String::from("null"));
        skyblock_core::canonical_chat_key(&json)
    };
    // SkySoft compacts before `ChatTimestamps.decorate`, so the merge key and
    // divider detection above never see the clock prefix. Prepend the clock
    // before recording identities so first occurrences, divider lines and the
    // repeated message all carry stable final line identities.
    if let Some(prefix) = skyblock_core::chat_timestamp_prefix() {
        let timestamp =
            CoreText::literal(prefix).with_color(::horizon_client_core::text::DARK_GRAY);
        let original = std::mem::replace(&mut message.content, CoreText::empty());
        message.content = CoreText::empty().append(timestamp).append(original);
    }
    let merge = compact.then(|| skyblock_core::compact_chat_line(
        &key,
        line_id(&message.content, message.added),
        divider,
    )).flatten();
    if let Some(merge) = &merge {
        tab_text.push_str(&skyblock_core::chat_counter(merge.count));
        // Remove the previously displayed occurrence(s) by identity, together
        // with the wrapped lines that belonged to them. Every other message
        // keeps its own content, styles, events, tag and signature.
        for target in &merge.remove {
            if let Some(index) = chat
                .messages
                .iter()
                .position(|old| line_id(&old.content, old.added) == *target)
            {
                let old = chat.messages.remove(index).unwrap();
                skyblock_core::forget_chat_tab_id(*target);
                let offset: usize = chat
                    .messages
                    .iter()
                    .take(index)
                    .map(|newer| newer.wrapped)
                    .sum();
                let shown = old.wrapped.min(chat.lines.len().saturating_sub(offset));
                if shown > 0 {
                    chat.lines.drain(offset..offset + shown);
                }
            }
        }
        message.content.push(
            CoreText::literal(skyblock_core::chat_counter(merge.count))
                .with_color(::horizon_client_core::text::GRAY),
        );
    }
    // Appending the grey suffix rebuilds the rendered span buffer. Record the
    // final identity so the next replacement removes the displayed message.
    // Dividers are never stored in the table.
    if compact && !divider {
        skyblock_core::identify_chat_line(&key, line_id(&message.content, message.added));
    }
    if chat.messages.len()>=chat.history_capacity() {
        if let Some(old)=chat.messages.back() {
            skyblock_core::forget_chat_tab_id(line_id(&old.content,old.added));
        }
    }
    if skyblock_core::chat_tab_visible(line_id(&message.content,message.added),&tab_text,
        message.source==ChatSource::Client) && chat.search.as_ref().is_none_or(|query|
        message.content.strip_legacy().plain().to_lowercase().contains(query.as_str())) {
        skyblock_core::chat_message_arrived();
    }
}
