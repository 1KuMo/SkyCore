fn intercept(game: &Game<'_>) -> ::core::ops::ControlFlow<bool> {
    let Some(pick) = game.crosshair_entity(false) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let Some(frame) = game.item_frames.iter().find(|f| {
        f.id as i32 == pick.id
            && f.item
                .as_ref()
                .is_some_and(|item| item.item.as_ref() == "minecraft:arrow")
    }) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let frames = game
        .item_frames
        .iter()
        .filter(|f| {
            f.pos[0] == -2
                && (120..=124).contains(&f.pos[1])
                && (75..=79).contains(&f.pos[2])
                && f.item
                    .as_ref()
                    .is_some_and(|item| item.item.as_ref() == "minecraft:arrow")
        })
        .map(|f| (f.pos, f.rotation))
        .collect::<Vec<_>>();
    if skyblock_core::block_completed_arrow(game.native_client_level(), frame.pos, &frames) {
        // Consume use entirely, before any packet, offhand or block fallback.
        ::core::ops::ControlFlow::Break(true)
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
