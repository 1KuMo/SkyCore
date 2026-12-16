fn snapshot(game: &Game<'_>, p: &horizon_protocol::packets::play::MapItemData) {
    if let Some(level) = game.native_client_level() {
        let fresh;
        let map = if let Some(map) = game.maps.data.get(&p.map_id) {
            map
        } else {
            fresh = MapData::fresh(0.0, 0.0, p.scale.max(0) as u8, game.dimension_id());
            &fresh
        };
        let mut data = mod_api::MapState {
            center: map.center,
            scale: map.scale,
            dimension: map.dimension.clone(),
            locked: p.locked,
            tracking: map.tracking,
            unlimited: map.unlimited,
            colors: map.colors.clone(),
        };
        if let Some(patch) = &p.patch {
            skyblock_core::apply_client_map_patch(
                &mut data.colors,
                [patch.start_x, patch.start_y, patch.width, patch.height],
                &patch.colors,
            );
        }
        let markers = if let Some(decorations) = &p.decorations {
            let types = game.remote.as_ref().and_then(|remote| remote.builtin.get("minecraft:map_decoration_type"));
            decorations.iter().filter_map(|marker| {
                Some(skyblock_core::ClientMapMarker {
                    sprite: decoration_sprite(types?.name(marker.kind)?)?.to_owned(),
                    x: marker.x,
                    z: marker.y,
                    rotation: (marker.rot & 15) as u8,
                })
            }).collect()
        } else {
            map.decorations
                .iter()
                .map(|marker| skyblock_core::ClientMapMarker {
                    sprite: marker.sprite.to_owned(),
                    x: marker.x,
                    z: marker.y,
                    rotation: marker.rot,
                })
                .collect()
        };
        let mut skins = game.mobs.iter().filter_map(|mob| {
            mob.skin.as_ref().map(|skin| (mob.id, skin.clone()))
        }).collect::<Vec<_>>();
        if let (Some(player), Some(model)) = (game.local_player(), game.player_model.as_ref())
            && let Some(skin) = &model.skin
        {
            skins.push((player.entity().id(), skin.clone()));
        }
        skyblock_core::observe_client_map(
            level,
            p.map_id,
            data,
            markers,
            skins,
        );
    }
}
