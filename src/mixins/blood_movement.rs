fn observe(game: &Game<'_>, id: i32, path: &Option<Path>) {
    let blood = skyblock_core::blood_camp_active();
    let dragons = skyblock_core::observing_m7_dragons();
    if !blood && !dragons {
        return;
    }
    let Some(path) = path.as_ref() else {
        return;
    };
    let Some(level) = game.native_client_level() else {
        return;
    };
    let Some(remote) = game.remote.as_ref() else {
        return;
    };
    if dragons
        && remote
            .entities
            .get(&id)
            .is_some_and(|entity| entity.kind == "minecraft:ender_dragon")
    {
        skyblock_core::observe_m7_dragon_position(level, id as u32, path.end());
    }
    if !blood {
        return;
    }
    let Some(stand) = game
        .armor_stands
        .iter()
        .find(|a| a.id == id as u32 && a.health > 0.0)
    else {
        return;
    };
    let head_kind = |equipment: &horizon_items::equipment::Equipment| {
        equipment
            .get(5)
            .filter(|s| s.item.as_ref() == "minecraft:player_head")
            .and_then(|s| s.data())
            .and_then(|d| d.other("minecraft:profile"))
            .and_then(horizon_client::skins::profile_skin_url_nbt)
            .map(|url| skyblock_core::blood_head_kind(&url))
            .unwrap_or(0)
    };
    if head_kind(&stand.equipment) != 2 {
        return;
    }
    let new = path.end();
    let Some(old) = remote.entities.get(&id).map(|t| t.position) else {
        return;
    };
    let watcher_near = game.mobs.iter().any(|mob| {
        if &*mob.kind.id != "minecraft:zombie" {
            return false;
        }
        let at = remote
            .entities
            .get(&(mob.id as i32))
            .map(|t| t.position)
            .unwrap_or([mob.position.x, mob.position.y, mob.position.z]);
        at.iter()
            .zip(old)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            <= 400.0
            && head_kind(&mob.extra.equipment) == 1
    });
    if watcher_near {
        skyblock_core::observe_blood_movement(level, id as u32, old, new);
    }
}
