fn restore(
    game: &Game<'_>,
    stack: &ItemStack,
    display: DisplayContext,
    owner: Option<&OwnerState>,
    seed: i32,
    hand: CitHand,
) -> ::core::ops::ControlFlow<ItemRenderState> {
    let Some(visual) = skycore_detexturify::visual_stack(game, stack) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    ::core::ops::ControlFlow::Break(game.resolve_item_in_hand(&visual, display, owner, seed, hand))
}
