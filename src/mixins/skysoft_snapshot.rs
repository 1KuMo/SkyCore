fn snapshot(game: &Game<'_>) {
    use horizon_gameplay::api_values::TryIntoApi;
    let Some(level) = game.native_client_level() else { return; };
    skyblock_core::observe_hud_fps(game.fps.round() as u32);
    if !skyblock_core::skysoft_snapshot_due(level) { return; }
    // A refused component conversion is not an empty slot.
    let Some(hotbar) = game.inventory.iter().take(9)
        .map(|s| s.as_ref().map(|s| s.try_into_api()).transpose().ok())
        .collect::<Option<Vec<_>>>() else { return; };
    let Some(armor) = game.armor.iter()
        .map(|s| s.as_ref().map(|s| s.try_into_api()).transpose().ok())
        .collect::<Option<Vec<_>>>() else { return; };
    let speed = game.player.as_ref()
        .and_then(|p| p.attribute("minecraft:movement_speed").ok())
        .map_or(0, |v| (v * 1000.0).round() as i32);
    skyblock_core::observe_skysoft_snapshot(level, skyblock_core::SkysoftHudSnapshot {
        hotbar, armor, selected: game.selected, level: game.experience.level,
        progress: game.experience.progress, speed,
        highlight_ticks: game.tool_highlight.timer,
        spectator: game.spectator(),
    });
}
