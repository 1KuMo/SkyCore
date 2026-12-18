fn restore(
    game: &Game<'_>,
    stack: &ItemStack,
    display: DisplayContext,
    owner: Option<&OwnerState>,
    seed: i32,
    hand: CitHand,
) -> ::core::ops::ControlFlow<ItemRenderState> {
    use horizon_core::nbt::Tag;
    let Some(extra) = stack.data() else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let Some(Tag::String(current)) = extra.other("minecraft:item_model") else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let current = current.to_string_lossy();
    if !current.starts_with("hypixel_skyblock:") {
        return ::core::ops::ControlFlow::Continue(());
    }
    let Some(data) = extra.other("minecraft:custom_data") else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let data = item_render::tag_json(data);
    let info = game.res.items().get(&stack.item);
    let group = horizon_client::cooldowns::group(stack, info.and_then(|i| i.use_cooldown.as_ref()));
    let Some(model) = skyblock_core::detexturify_model(
        &current, &data.to_string(), game.cooldowns.is_on_cooldown(&group),
    ) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    // Clone-on-write copy used exclusively by the renderer. Recursion terminates
    // because restored models no longer belong to hypixel_skyblock.
    if model.starts_with("hypixel_skyblock:") {
        return ::core::ops::ControlFlow::Continue(());
    }
    let mut visual = stack.clone();
    visual.data_mut().set_other("minecraft:item_model", Some(Tag::String(model.as_str().into())));
    visual.data_mut().set_other("minecraft:tooltip_style", None);
    if model == "minecraft:player_head" && extra.other("minecraft:profile").is_none() {
        if let Some(texture) = data["id"].as_str().and_then(skyblock_core::detexturify_head_texture) {
            let property = Tag::Compound([
                ("name".into(), Tag::String("textures".into())),
                ("value".into(), Tag::String(texture.into())),
            ].into_iter().collect());
            let profile = Tag::Compound([
                ("properties".into(), Tag::List(vec![property])),
            ].into_iter().collect());
            visual.data_mut().set_other("minecraft:profile", Some(profile));
        }
    }
    ::core::ops::ControlFlow::Break(game.resolve_item_in_hand(&visual, display, owner, seed, hand))
}
