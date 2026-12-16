fn intercept(game: &mut Game<'_>, all: bool) -> ::core::ops::ControlFlow<()> {
    let uuid = game.local_held_stack(mod_api::Hand::Main)
        .and_then(|stack| stack.extra.as_ref())
        .and_then(|extra| extra.other("minecraft:custom_data"))
        .and_then(|data| data.get("uuid"))
        .and_then(|tag| match tag {
            horizon_core::nbt::Tag::String(value) => Some(value.to_string_lossy()),
            _ => None,
        });
    match skyblock_core::protected_drop_decision(game.native_client_level(), uuid.as_deref(), all) {
        skyblock_core::WorldDropDecision::Vanilla => ::core::ops::ControlFlow::Continue(()),
        skyblock_core::WorldDropDecision::Block => ::core::ops::ControlFlow::Break(()),
        skyblock_core::WorldDropDecision::UltimateIntentOnly => {
            // Same physical Q intent as vanilla, but no take_held_drop and no
            // swing/predicted inventory deletion. Hypixel handles the ability.
            game.remote_send_carried();
            game.send_action(5);
            ::core::ops::ControlFlow::Break(())
        }
    }
}
