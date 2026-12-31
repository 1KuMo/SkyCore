fn intercept(game: &Game<'_>) -> ::core::ops::ControlFlow<bool> {
    let Some(pick) = game.crosshair_entity(false) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let is_arrow = |frame: &&horizon_client::entities::ItemFrame| {
        frame.pos[0] == -2
            && (120..=124).contains(&frame.pos[1])
            && (75..=79).contains(&frame.pos[2])
            && frame.item.as_ref().is_some_and(|item| item.item.as_ref() == "minecraft:arrow")
    };
    let Some(frame) = game.item_frames.iter().filter(is_arrow).find(|frame| frame.id as i32 == pick.id)
    else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let frames = game.item_frames.iter().filter(is_arrow)
        .map(|frame| (frame.pos, frame.rotation)).collect::<Vec<_>>();
    if skyblock_core::block_completed_arrow(
        game.native_client_level(), frame.pos, &frames, game.remote_shift_down(),
    ) {
        // Consume use entirely, before any packet, offhand or block fallback.
        ::core::ops::ControlFlow::Break(true)
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
