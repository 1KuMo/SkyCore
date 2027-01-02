fn observe(game: &Game<'_>) {
    use crate::game::api_values::TryIntoApi;

    if let Some(level) = game.native_client_level() {
        if let Some(remote) = &game.remote {
            skyblock_core::observe_client_identity(level, &remote.profile_name);
            if game.keys.held(horizon_client::actions::Action::Playerlist) {
                let skins = remote
                    .listed_tab_players()
                    .into_iter()
                    .map(|player| {
                        let skin = if game.gui.atlas.sprites.contains_key(&player.skin) {
                            player.skin
                        } else {
                            horizon_client::tab_list::default_skin(player.uuid).to_owned()
                        };
                        (player.uuid, skin)
                    })
                    .collect();
                skyblock_core::observe_tab_skins(level, skins);
            }
        }
        let mut lines = Vec::new();
        let sidebar = game.sidebar_objective().and_then(|objective| {
            let title = objective.display_text().resolve_legacy();
            lines.push(title.plain());
            let mut styled = Vec::new();
            let board = &game.score.board;
            let mut entries = board.list_scores(&objective.name);
            entries.sort_by(|a, b| {
                b.value.cmp(&a.value).then_with(|| {
                    a.owner
                        .to_ascii_lowercase()
                        .cmp(&b.owner.to_ascii_lowercase())
                })
            });
            for entry in entries {
                let name = match board.players_team(&entry.owner) {
                    Some(team) => team.formatted_name(entry.owner_name()),
                    None => entry.owner_name(),
                }
                .resolve_legacy();
                if !entry.is_hidden() && lines.len() <= 15 {
                    lines.push(name.plain());
                }
                if let Ok(name) = name.try_into_api() {
                    styled.push(name);
                }
            }
            Some((title.try_into_api().ok()?, styled))
        });
        skyblock_core::observe_prism_sidebar(level, sidebar);
        skyblock_core::observe_dungeon_sidebar(level, &lines);
    }
}
