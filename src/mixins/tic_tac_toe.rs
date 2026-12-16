fn observe(game: &Game<'_>) {
    if let Some(level) = game.native_client_level() {
        let frames = game.item_frames.iter().filter_map(|frame| {
            let id = frame.item.as_ref().and_then(super::maps::map_id)?;
            let color = game.maps.data.get(&id)
                .and_then(|map| map.colors.get(8256)).copied();
            Some((frame.pos, color))
        }).collect();
        skyblock_core::observe_tic_tac_toe_frames(level, frames);
        let arrows=game.item_frames.iter().filter(|frame|
            frame.pos[0]==-2 && (120..=124).contains(&frame.pos[1]) && (75..=79).contains(&frame.pos[2])
            && frame.item.as_ref().is_some_and(|item|item.item.as_ref()=="minecraft:arrow"))
            .map(|frame|(frame.pos,frame.rotation)).collect();
        skyblock_core::observe_device_frames(level,arrows);
    }
}
