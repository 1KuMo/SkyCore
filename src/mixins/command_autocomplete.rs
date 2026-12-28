fn complete(
    value: ((usize, usize), Vec<Suggestion>, bool),
    screen: &ChatScreen,
    commands: &Commands,
) -> ((usize, usize), Vec<Suggestion>, bool) {
    let command = &screen.input.value;
    let end = byte_at(command, screen.input.cursor);
    let input = &command[..end];
    let registries = commands.registries;
    let Some((start, candidates)) = skyblock_core::skyblock_command_suggestions(
        input, &registries.players, &registries.custom_completions,
    ) else {
        return value;
    };
    if candidates.is_empty() {
        return value;
    }
    let (_, mut list, ask_server) = value;
    list.extend(candidates.into_iter().map(|text| Suggestion {
        range: (start, end),
        text,
        tooltip: None,
        int_value: None,
    }));
    let (range, list) = merge_suggestions(input, list);
    (range, list, ask_server)
}
