fn observe(game: &Game<'_>) {
    let Some(level) = game.native_client_level() else {
        return;
    };
    let (maps, align) = skyblock_core::dungeon_frame_observers(level);
    if !maps && !align {
        return;
    }
    let mut map_frames = Vec::new();
    let mut arrow_frames = Vec::new();
    for frame in &game.item_frames {
        let [x, y, z] = frame.pos;
        if maps
            && (70..=72).contains(&y)
            && let Some(id) = frame.item.as_ref().and_then(crate::game::maps::map_id)
        {
            let color = game
                .maps
                .data
                .get(&id)
                .and_then(|map| map.colors.get(8256))
                .copied();
            map_frames.push((frame.pos, color));
        }
        if align
            && x == -2
            && (120..=124).contains(&y)
            && (75..=79).contains(&z)
            && frame
                .item
                .as_ref()
                .is_some_and(|item| item.item.as_ref() == "minecraft:arrow")
        {
            arrow_frames.push((frame.pos, frame.rotation));
        }
    }
    if maps {
        skyblock_core::observe_tic_tac_toe_frames(level, map_frames);
    }
    if align {
        skyblock_core::observe_device_frames(level, arrow_frames);
    }
}
