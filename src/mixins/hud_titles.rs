fn hud_titles(game: &mut Game<'_>) {
    let names = skyblock_core::party_display_skin_names();
    if !names.is_empty() && let Some(remote) = &game.remote {
        let online = remote.online_mode;
        let members: Vec<_> = remote.tab_players.values().filter_map(|player| {
            let name = player.name.to_ascii_lowercase();
            if !names.contains(&name) {
                return None;
            }
            let skin = remote.skins.get(&player.uuid).cloned()
                .unwrap_or_else(|| horizon_client::tab_list::default_skin(player.uuid).to_owned());
            Some((name, player.uuid, skin))
        }).collect();
        let mut skins: Vec<_> = members.into_iter()
            .map(|(name, uuid, skin)| (name, game.face_skin(uuid, &skin))).collect();
        if online {
            for name in names {
                if skins.iter().any(|(present, _)| present == &name) {
                    continue;
                }
                // Reuse Horizon's paced, bounded player-head profile resolver.
                let skin = horizon_client::skins::head_skin(
                    &serde_json::Value::String(name.clone()),
                    &mut game.skin_profiles.borrow_mut(),
                    &mut game.skin_downloads.borrow_mut(),
                    |location| game.gui.atlas.sprites.contains_key(location),
                );
                skins.push((name, skin));
            }
        }
        skyblock_core::update_party_display_skins(skins);
    }
    if let Some(message)=skyblock_core::take_mask_alert() {
        use horizon_core::nbt::{Tag,JavaString};
        let title=Tag::Compound([
            (JavaString::from("text"),Tag::String(message.into())),
            (JavaString::from("color"),Tag::String("white".into())),
        ].into());
        game.titles.set_times(0,20,5);
        game.titles.set_title(horizon_client::entity_nbt::name_text(&title));
    }
    if skyblock_core::take_blood_camp_title() {
        use horizon_core::nbt::{Tag, JavaString};
        let title = Tag::Compound([
            (JavaString::from("text"), Tag::String("Kill Mobs".into())),
            (JavaString::from("color"), Tag::String("red".into())),
        ].into());
        game.titles.set_times(0, 20, 5);
        game.titles.set_title(horizon_client::entity_nbt::name_text(&title));
    }
    if skyblock_core::take_device_completion_title() {
        use horizon_core::nbt::{Tag, JavaString};
        let title = Tag::Compound([
            (JavaString::from("text"), Tag::String("Device Complete".into())),
            (JavaString::from("color"), Tag::String("green".into())),
        ].into());
        game.titles.set_times(0, 20, 5);
        game.titles.set_title(horizon_client::entity_nbt::name_text(&title));
    }
}
