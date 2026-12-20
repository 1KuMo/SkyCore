fn hearts(
    game: &mut Game<'_>,
    inputs: &mod_api::client::hud_layout::HealthInputs,
    wi: i32,
    hi: i32,
    draws: &mut Option<Vec<mod_api::client::hud_layout::GuiDraw>>,
) {
    let Some(level) = game.native_client_level() else {
        return;
    };
    if !skyblock_core::skysoft_hud_active(level) {
        return;
    }
    if inputs.health <= 0.0 {
        skyblock_core::clear_server_absorption();
        return;
    }
    let Some(remote) = game.remote.as_ref() else {
        return;
    };
    let amount =
        skyblock_core::server_absorption_amount(level, remote.entity_id, inputs.absorption);
    // Respect another mod's full HUD replacement. Leave the vanilla path alone
    // when it already has the authoritative amount.
    if draws.is_some() || amount == inputs.absorption {
        return;
    }
    let corrected = mod_api::client::hud_layout::HealthInputs {
        absorption: amount,
        ..*inputs
    };
    let mut blink = game.health_hud.heart_blink(inputs.tick);
    game.native_heart_blink(&mut blink);
    let mut rows = Vec::new();
    game.health_hud
        .layout_into_with_heart_blink(&corrected, wi, hi, blink, &mut rows);
    *draws = Some(rows);
}
