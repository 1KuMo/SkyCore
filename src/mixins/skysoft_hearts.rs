fn hearts(game: &Game<'_>, draws: &[hud_layout::GuiDraw], height: i32) {
    let Some(level) = game.native_client_level() else {
        return;
    };
    if !skyblock_core::skysoft_hud_active(level) {
        return;
    }
    let metrics = game.player.as_ref().map(|p| {
        let current = p.health.health().ceil();
        let maximum = (p.attribute("minecraft:max_health").unwrap_or(20.0) as f32).max(current);
        let native_absorption = p.health.absorption();
        let absorption = game
            .remote
            .as_ref()
            .map_or(native_absorption, |remote| {
                skyblock_core::server_absorption_amount(level, remote.entity_id, native_absorption)
            })
            .ceil() as i32;
        (maximum, absorption)
    });
    let stack_height = metrics.map_or(9, |(maximum, absorption)| {
        skyblock_core::skysoft_heart_stack_height(maximum, absorption)
    });
    let steady = metrics
        .filter(|_| skyblock_core::skysoft_stop_heart_bobbing())
        .map(|(maximum, absorption)| {
            (maximum.max(game.health_hud.display_health as f32), absorption)
        });
    let mut slot = steady.map_or(0, |(maximum, absorption)| {
        (maximum / 2.0).ceil() as i32 + (absorption as f32 / 2.0).ceil() as i32
    });
    let hearts = draws
        .iter()
        .filter_map(|draw| {
            if let hud_layout::GuiDraw::Sprite {
                sprite,
                x,
                y,
                w,
                h,
                region,
                color,
                blend,
            } = draw
            {
                if sprite.contains("hud/heart/") {
                    let mut y = *y;
                    if let Some((maximum, absorption)) = steady {
                        if sprite.contains("hud/heart/container") {
                            slot -= 1;
                        }
                        y = skyblock_core::skysoft_stable_heart_y(
                            slot, maximum, absorption, height,
                        );
                    }
                    return Some(mod_api::GuiDraw::Sprite {
                        sprite: sprite.clone(),
                        x: *x,
                        y,
                        w: *w,
                        h: *h,
                        region: *region,
                        color: *color,
                        blend: *blend,
                    });
                }
            }
            None
        })
        .collect();
    skyblock_core::observe_skysoft_hearts(level, hearts, stack_height);
}
