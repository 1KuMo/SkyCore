fn observe(game: &Game<'_>, stage: mod_api::RenderLevelStage) {
    if stage != mod_api::RenderLevelStage::AfterLevel {
        return;
    }
    skyblock_core::observe_livid_blindness(game.potions.effects.get("blindness").is_some());
    let data = game
        .local_held_stack(mod_api::Hand::Main)
        .and_then(|stack| stack.data())
        .and_then(|data| data.other("minecraft:custom_data"));
    let id = match data.and_then(|data| data.get("id")) {
        Some(horizon_core::nbt::Tag::String(id)) => Some(id.0.as_slice()),
        _ => None,
    };
    let merged = matches!(
        data.and_then(|data| data.get("ethermerge")),
        Some(horizon_core::nbt::Tag::Byte(1))
    );
    let tuners = match data.and_then(|data| data.get("tuned_transmission")) {
        Some(horizon_core::nbt::Tag::Byte(n)) => *n,
        _ => 0,
    };
    skyblock_core::observe_held_ability(id, merged, tuners);
}
